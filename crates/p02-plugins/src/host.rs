use std::fmt;
use std::sync::{Arc, OnceLock, Weak};

use p02_contracts::{
    CharacterStorage, DatabaseOpener, Declaration, DuplicateToolError, FactoryInput,
    FileStoreBackend, HOST_PLUGIN, Manifest, PluginError, PluginToolDefinition,
    PluginToolDefinitions, ProvidedTool, Registration, RegistrationError, RuntimePlugin,
    SessionHistoryFeed, StoreAccess,
};
use p02_core::{Calendar, SleepTimes};
use p02_phone::Chats;
use p02_shared::Identifier;
use p02_world::{NeedsDefinition, WORLD_PLUGIN, WorldDefinition};
use serde_json::{Map, Value};

use crate::boundary::{RecordLabelsError, within_label_allowance};
use crate::config_control::ConfigControl;
use crate::confirmation::Confirmer;
use crate::lifecycle::{HookPhaseReport, Lifecycle};
use crate::management;
use crate::phone::{self, AppCatalog, AppInternet, Connections, PHONE_PLUGIN};
use crate::policy;
use crate::turn::Turn;
use crate::world::{self, LivingThere};

/// Builds an instance of a plugin from its manifest and resolved config: a
/// plugin's `create`, or any function of its shape.
pub(crate) type Factory =
    dyn Fn(&FactoryInput<'_>) -> Result<Arc<dyn RuntimePlugin>, PluginError> + Send + Sync;

/// Runs the plugins one character enables, in the order they were given:
/// each hook under its plugin's budget and failure policy, each tool call
/// by its tool's concurrency, and everything a plugin returns through the
/// output boundary before the model or the log sees it. A plugin its
/// character leaves disabled is never given to the host.
pub struct PluginHost {
    core: Arc<Core>,
}

/// The plugins a character enables, and what the host serves them with.
pub struct PluginHostBuilder {
    storage: Arc<dyn CharacterStorage>,
    plugins: Vec<Setup>,
    confirmer: Arc<dyn Confirmer>,
    config_control: Arc<dyn ConfigControl>,
    catalog: Arc<AppCatalog>,
    internet: Arc<AppInternet>,
    connections: Arc<dyn Connections>,
    chats: Arc<dyn Chats>,
    world: Option<WorldParts>,
    sleep: Option<SleepTimes>,
    calendar: Calendar,
}

/// What the world's plugin is built with: the package of the world she
/// lives in, when one is here, what her package says of her needs, the
/// world's files in the home, and who lives there now.
#[derive(Debug)]
struct WorldParts {
    package: Option<WorldDefinition>,
    needs: Option<NeedsDefinition>,
    files: Arc<dyn FileStoreBackend>,
    living_there: Arc<dyn LivingThere>,
}

/// A plugin as it is enabled: its manifest, the values its character's
/// settings give it by field name, and its factory.
struct Setup {
    manifest: Manifest,
    authored: Map<String, Value>,
    factory: Box<Factory>,
}

pub(crate) struct Core {
    pub(crate) slots: Vec<Slot>,
    /// The tools the model is offered, by which a call is routed.
    offered: PluginToolDefinitions,
    pub(crate) confirmer: Arc<dyn Confirmer>,
}

/// One enabled plugin: its manifest, its instance, and the handles its
/// grants reach.
pub(crate) struct Slot {
    pub(crate) manifest: Manifest,
    plugin: Arc<dyn RuntimePlugin>,
    pub(crate) capabilities: Capabilities,
}

pub(crate) struct Capabilities {
    pub(crate) turn_text: bool,
    pub(crate) file_store: Option<(Arc<dyn FileStoreBackend>, StoreAccess)>,
    pub(crate) session_history: Option<Arc<dyn SessionHistoryFeed>>,
    pub(crate) databases: Option<Arc<dyn DatabaseOpener>>,
}

/// A call the host routes: the plugin that offers the tool, and the tool.
pub(crate) struct Route<'a> {
    pub(crate) slot: &'a Slot,
    pub(crate) tool: &'a ProvidedTool,
}

/// The host its own plugin manages, once the host is built. It is held
/// weakly, since the host holds the plugin.
#[derive(Clone, Debug, Default)]
pub(crate) struct HostLink(Arc<OnceLock<Weak<Core>>>);

/// Why a set of plugins was refused at activation.
#[derive(Debug, thiserror::Error)]
pub enum ActivationError {
    #[error("plugin \"{0}\" is enabled twice")]
    DuplicatePlugin(Identifier),
    #[error("plugin \"{plugin_id}\" has redaction labels its records cannot carry")]
    RedactionLabels {
        plugin_id: Identifier,
        #[source]
        source: RecordLabelsError,
    },
    #[error("plugin \"{plugin_id}\" could not be built")]
    Build {
        plugin_id: Identifier,
        #[source]
        source: BuildPluginError,
    },
    #[error(transparent)]
    DuplicateTool(DuplicateToolError),
}

/// Why a plugin gave the host no instance to serve: its factory failed, or
/// the instance contradicts its manifest.
#[derive(Debug, thiserror::Error)]
pub enum BuildPluginError {
    #[error(transparent)]
    Factory(PluginError),
    #[error(transparent)]
    Registration(#[from] RegistrationError),
}

impl PluginHost {
    /// The plugins of a character whose storage is `storage`, who is asked
    /// through `confirmer` before an approval-gated call takes effect,
    /// whose settings `config_control` reads and changes for the host's own
    /// plugin, and whose phone reads the App Store's catalog through
    /// `catalog`, has her apps' requests made through `internet`, their
    /// questions asked through the person's `connections`, and shows her
    /// conversation with the person as `chats` reads it.
    #[must_use]
    pub fn builder(
        storage: Arc<dyn CharacterStorage>,
        confirmer: Arc<dyn Confirmer>,
        config_control: Arc<dyn ConfigControl>,
        catalog: Arc<AppCatalog>,
        internet: Arc<AppInternet>,
        connections: Arc<dyn Connections>,
        chats: Arc<dyn Chats>,
    ) -> PluginHostBuilder {
        PluginHostBuilder {
            storage,
            plugins: Vec::new(),
            confirmer,
            config_control,
            catalog,
            internet,
            connections,
            chats,
            world: None,
            sleep: None,
            calendar: Calendar::THEIRS,
        }
    }

    /// The enabled plugins, in the order their hooks run.
    pub fn plugin_ids(&self) -> impl Iterator<Item = &Identifier> {
        self.core.slots.iter().map(|slot| slot.manifest.id())
    }

    /// The plugin tools the model is offered, each name once.
    #[must_use]
    pub fn tool_definitions(&self) -> &PluginToolDefinitions {
        self.core.offered()
    }

    /// Ends every plugin: each `onShutdown` serves no turn and runs only
    /// reading, its store read-only and no database open to it, and what
    /// failed is reported. Work a hook left running is not waited for; the
    /// host is gone afterwards, so nothing runs a hook again.
    pub async fn shutdown(self) -> HookPhaseReport {
        self.core
            .run_lifecycle(&Lifecycle::Shutdown, &Turn::end())
            .await
    }

    pub(crate) fn core(&self) -> &Arc<Core> {
        &self.core
    }
}

impl PluginHostBuilder {
    /// The world she lives in: its package, `package`, when one is here to
    /// make its living world from, what her package says of her needs,
    /// `needs`, none when it says she has none, the world's files in the
    /// home, `files`, and who lives there now, `living_there`: what the
    /// world's plugin is built with, and the store it is handed in the
    /// place of one in her data.
    #[must_use]
    pub fn world(
        mut self,
        package: Option<WorldDefinition>,
        needs: Option<NeedsDefinition>,
        files: Arc<dyn FileStoreBackend>,
        living_there: Arc<dyn LivingThere>,
    ) -> Self {
        self.world = Some(WorldParts {
            package,
            needs,
            files,
            living_there,
        });
        self
    }

    /// When her package says she winds down and gets up, none when it says
    /// nothing: what her phone is built with, for her Clock to take once.
    #[must_use]
    pub fn sleep(mut self, sleep: Option<SleepTimes>) -> Self {
        self.sleep = sleep;
        self
    }

    /// The calendar of the world she lives in, the person's until it is
    /// given: what her phone tells its dates in, and her world's plugins
    /// read.
    #[must_use]
    pub fn calendar(mut self, calendar: Calendar) -> Self {
        self.calendar = calendar;
        self
    }

    /// Enables a plugin, to be built from `manifest` and `authored`, the
    /// values its character's settings give it by field name. Its hooks run
    /// after those of every plugin added before it. The host's own plugin,
    /// `runtime.plugin`, the host builds itself, linked to it; her phone,
    /// with the App Store's catalog, the internet her apps reach, the
    /// person's connections they ask a model through, when her package says
    /// she sleeps and her world's calendar; and the world's, with the world
    /// she lives in, what her package says of her needs and her world's
    /// calendar, whatever factory comes with them.
    #[must_use]
    pub fn plugin(
        mut self,
        manifest: Manifest,
        authored: Map<String, Value>,
        factory: impl Fn(&FactoryInput<'_>) -> Result<Arc<dyn RuntimePlugin>, PluginError>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        self.plugins.push(Setup {
            manifest,
            authored,
            factory: Box::new(factory),
        });
        self
    }

    /// Builds every plugin and holds the set to the host's rules: one
    /// instance per plugin, each matching its manifest and with labels its
    /// records can carry, and each tool name offered to the model by one
    /// plugin alone.
    ///
    /// # Errors
    ///
    /// [`ActivationError`] for the first plugin enabled twice, with more
    /// labels than a record has room for, or that cannot be built, or the
    /// first tool name two plugins provide.
    pub fn activate(self) -> Result<PluginHost, ActivationError> {
        let host = HostLink::default();
        let mut slots: Vec<Slot> = Vec::with_capacity(self.plugins.len());
        let mut definitions = Vec::new();

        for Setup {
            manifest,
            authored,
            factory,
        } in self.plugins
        {
            let plugin_id = manifest.id().clone();

            if slots.iter().any(|slot| slot.manifest.id() == &plugin_id) {
                return Err(ActivationError::DuplicatePlugin(plugin_id));
            }

            within_label_allowance(manifest.runtime_policy().redaction_labels()).map_err(
                |source| ActivationError::RedactionLabels {
                    plugin_id: plugin_id.clone(),
                    source,
                },
            )?;

            let (factory, store) = match (plugin_id.as_str(), &self.world) {
                (HOST_PLUGIN, _) => (
                    management::factory(&host, Arc::clone(&self.config_control)),
                    None,
                ),
                (PHONE_PLUGIN, _) => (
                    phone::factory(
                        Arc::clone(&self.catalog),
                        Arc::clone(&self.internet),
                        Arc::clone(&self.connections),
                        Arc::clone(&self.chats),
                        self.sleep,
                        self.calendar,
                    ),
                    None,
                ),
                (
                    WORLD_PLUGIN,
                    Some(WorldParts {
                        package,
                        needs,
                        files,
                        living_there,
                    }),
                ) => (
                    world::factory(
                        package.clone(),
                        needs.clone(),
                        Arc::clone(living_there),
                        self.calendar,
                    ),
                    Some(Arc::clone(files)),
                ),
                _ => (factory, None),
            };
            let registration =
                build(&manifest, &authored, &factory).map_err(|source| ActivationError::Build {
                    plugin_id: plugin_id.clone(),
                    source,
                })?;

            definitions.extend(
                registration
                    .tools()
                    .iter()
                    .map(|tool| PluginToolDefinition {
                        plugin_id: plugin_id.clone(),
                        tool: tool.clone(),
                    }),
            );
            slots.push(Slot {
                capabilities: Capabilities::reached(&manifest, self.storage.as_ref(), store),
                manifest,
                plugin: Arc::clone(registration.plugin()),
            });
        }

        let core = Arc::new(Core {
            slots,
            offered: PluginToolDefinitions::new(definitions)
                .map_err(ActivationError::DuplicateTool)?,
            confirmer: self.confirmer,
        });

        host.attach(&core);
        Ok(PluginHost { core })
    }
}

/// Builds `manifest`'s plugin with its config resolved from `authored`
/// against that manifest, and checks the instance against it.
fn build(
    manifest: &Manifest,
    authored: &Map<String, Value>,
    factory: &Factory,
) -> Result<Registration, BuildPluginError> {
    let plugin =
        factory(&FactoryInput::new(manifest, authored)).map_err(BuildPluginError::Factory)?;

    Ok(Registration::new(manifest.clone(), plugin)?)
}

impl Core {
    pub(crate) fn declaring(&self, declaration: Declaration) -> impl Iterator<Item = &Slot> {
        self.slots
            .iter()
            .filter(move |slot| slot.manifest.declares(declaration))
    }

    pub(crate) fn offered(&self) -> &PluginToolDefinitions {
        &self.offered
    }

    /// The tools the model is offered of plugin `plugin_id`.
    pub(crate) fn offered_by<'a>(
        &'a self,
        plugin_id: &'a Identifier,
    ) -> impl Iterator<Item = &'a ProvidedTool> {
        self.offered
            .definitions()
            .iter()
            .filter(move |definition| &definition.plugin_id == plugin_id)
            .map(|definition| &definition.tool)
    }

    /// Where a call of `tool_name` goes. A tool the model is not offered
    /// goes nowhere, whichever plugin provides it, as the turn never
    /// declared it.
    pub(crate) fn route(&self, tool_name: &str) -> Option<Route<'_>> {
        let definition = self.offered.get(tool_name)?;
        let slot = self
            .slots
            .iter()
            .find(|slot| slot.manifest.id() == &definition.plugin_id)?;

        Some(Route {
            slot,
            tool: &definition.tool,
        })
    }
}

impl Slot {
    /// The plugin's instance, for a hook to hold while it runs.
    pub(crate) fn plugin(&self) -> Arc<dyn RuntimePlugin> {
        Arc::clone(&self.plugin)
    }
}

impl Capabilities {
    /// What `manifest` requests of the host, over her `storage`; its file
    /// store is `store` when the host hands it one in the place of its own
    /// in her data, as it hands the world's plugin the world's files.
    fn reached(
        manifest: &Manifest,
        storage: &dyn CharacterStorage,
        store: Option<Arc<dyn FileStoreBackend>>,
    ) -> Self {
        let grants = policy::access::grants(manifest.requested_access());
        let plugin_id = manifest.id();

        Self {
            turn_text: grants.turn_text,
            file_store: grants.file_store.map(|access| {
                (
                    store.unwrap_or_else(|| storage.file_store(plugin_id)),
                    access,
                )
            }),
            session_history: grants.session_history.then(|| storage.session_history()),
            databases: grants.databases.then(|| storage.databases(plugin_id)),
        }
    }
}

impl HostLink {
    fn attach(&self, core: &Arc<Core>) {
        // A link is attached once, by the activation that made it.
        let _ = self.0.set(Arc::downgrade(core));
    }

    /// The host, while it serves.
    pub(crate) fn core(&self) -> Result<Arc<Core>, PluginError> {
        self.0
            .get()
            .and_then(Weak::upgrade)
            .ok_or_else(|| PluginError::new("the plugin host this plugin manages has stopped"))
    }
}

impl fmt::Debug for PluginHost {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PluginHost")
            .field("plugins", &self.plugin_ids().collect::<Vec<_>>())
            .field("confirmer", &self.core.confirmer)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for PluginHostBuilder {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PluginHostBuilder")
            .field(
                "plugins",
                &self
                    .plugins
                    .iter()
                    .map(|setup| setup.manifest.id())
                    .collect::<Vec<_>>(),
            )
            .field("storage", &self.storage)
            .field("confirmer", &self.confirmer)
            .field("config_control", &self.config_control)
            .field("catalog", &self.catalog)
            .field("internet", &self.internet)
            .field("connections", &self.connections)
            .field("chats", &self.chats)
            .field("world", &self.world)
            .field("sleep", &self.sleep)
            .field("calendar", &self.calendar)
            .finish()
    }
}
