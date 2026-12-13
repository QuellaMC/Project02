//! The plugins the person adds to a world from a file, and the one list of a
//! living world's plugins: its package's, while it is at hand, then those
//! the person added, in the order they added them. `plugins.json`, among
//! the living world's files, holds what the person said of its plugins,
//! whole: under `added`, those they added, by id, each kept as
//! `plugins/<plugin id>.txt`; under `quiet`, for each character by id, the
//! plugins they said may not wake her. A plugin's file is judged as its
//! world's package judges one, and only the plugins the person added can be
//! removed.

use std::collections::BTreeMap;
use std::sync::Arc;

use p02_contracts::{LeasedFiles, StoreError};
use p02_shared::Identifier;
use serde::Deserialize;
use serde_json::json;

use crate::definition::WorldDefinition;
use crate::kept::Kept;
use crate::plugin::Plugin;

const PATH: &str = "plugins.json";

/// The most plugins the person adds to a world.
const MOST_ADDED: usize = 8;

/// What the person said of the world's plugins: those they added, by id, in
/// the order they added them; and for each character, by id, the plugins
/// that may not wake her, by id.
#[derive(Debug)]
pub(crate) struct Said {
    pub(crate) added: Vec<Identifier>,
    pub(crate) quiet: BTreeMap<Identifier, Vec<Identifier>>,
}

/// A living world's plugins: its package's, while it is at hand, then those
/// the person added, in the order they added them; and the ids of those the
/// person added.
#[derive(Clone, Debug, Default)]
pub(crate) struct Plugins {
    pub(crate) all: Vec<Arc<Plugin>>,
    pub(crate) added: Vec<Identifier>,
}

/// Why the person's change to her world's plugins is not made, said to
/// them, or the world's files failing.
#[derive(Debug, thiserror::Error)]
pub enum WorldPluginError {
    /// A file that makes no plugin, in the words of the first rule it
    /// breaks.
    #[error("{0}")]
    NotAPlugin(String),
    /// A plugin of an id that a plugin of her world's package has, which
    /// is named.
    #[error("her world comes with a plugin of the same id, {0}")]
    IdTaken(String),
    #[error("her world has room for no more plugins from a file: remove one to add another")]
    NoRoom,
    /// A plugin of her world's package, by its name.
    #[error("{0} comes with her world and cannot be removed")]
    ComesWithWorld(String),
    #[error("there is no plugin \"{0}\" in her world")]
    NoPlugin(String),
    /// A plugin that does not say it wakes her, by its name: its rings
    /// give her no moment, so there is nothing to let it do.
    #[error("{0} cannot wake her, so there is nothing to change")]
    CannotWake(String),
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl Said {
    /// What `files` keep, read forgivingly: no file, or a member that does
    /// not read, is nothing said.
    pub(crate) fn read(files: &dyn LeasedFiles) -> Result<Self, StoreError> {
        let said = files.read_json(PATH)?;
        let member = |name: &str| said.as_ref().and_then(|said| said.get(name));

        Ok(Self {
            added: member("added")
                .and_then(|added| Vec::deserialize(added).ok())
                .unwrap_or_default(),
            quiet: member("quiet")
                .and_then(|quiet| BTreeMap::deserialize(quiet).ok())
                .unwrap_or_default(),
        })
    }

    /// Replaces what `files` keep with this, whole.
    pub(crate) fn write(&self, files: &mut dyn LeasedFiles) -> Result<(), StoreError> {
        files.write_json(PATH, &json!({"added": self.added, "quiet": self.quiet}))
    }

    /// Whether the person said the plugin of id `plugin` may not wake `her`.
    pub(crate) fn quiets(&self, her: &Identifier, plugin: &Identifier) -> bool {
        self.quiet
            .get(her)
            .is_some_and(|quiet| quiet.contains(plugin))
    }
}

impl Plugins {
    /// The plugins of the world `files` keep, `package` being its package
    /// while it is at hand; and what was passed over, a sentence each: a
    /// plugin the person added whose file is gone or makes no plugin, or
    /// whose id one before it has.
    ///
    /// # Errors
    ///
    /// The store's, when it fails.
    pub(crate) fn read(
        files: &dyn LeasedFiles,
        package: Option<&WorldDefinition>,
    ) -> Result<(Self, Vec<String>), StoreError> {
        let mut plugins = Self {
            all: package
                .map(WorldDefinition::plugins)
                .unwrap_or_default()
                .to_vec(),
            added: Vec::new(),
        };
        let mut passed_over = Vec::new();

        for id in Said::read(files)?.added {
            let made = match files.read_text(&file(&id))? {
                Some(text) => Plugin::made(&text),
                None => Err("its file is gone".to_owned()),
            };

            match made {
                Ok(plugin) if plugins.all.iter().any(|held| held.id() == plugin.id()) => {
                    passed_over.push(format!(
                        "a second plugin \"{}\" in the world was passed over",
                        plugin.id()
                    ));
                }
                Ok(plugin) => {
                    plugins.added.push(plugin.id().clone());
                    plugins.all.push(plugin);
                }
                Err(why) => passed_over.push(format!(
                    "the plugin \"{id}\" added from a file was passed over: {why}"
                )),
            }
        }

        Ok((plugins, passed_over))
    }
}

/// The plugin `text`, a file, would add to the world `files` keep, judged
/// as adding it judges it, and neither written nor kept among the plugins
/// made: a file looked at is no plugin of any world.
///
/// # Errors
///
/// As [`add_plugin`] refuses it, or the store's.
pub fn preview_plugin(
    files: &dyn LeasedFiles,
    package: Option<&WorldDefinition>,
    text: &str,
) -> Result<Arc<Plugin>, WorldPluginError> {
    let plugin = Plugin::new(text).map_err(WorldPluginError::NotAPlugin)?;

    judge(&Said::read(files)?, package, &plugin)?;
    Ok(Arc::new(plugin))
}

/// Adds the plugin `text`, a file, makes to the world `files` keep, for
/// everyone living there: its file is kept among the world's, and it comes
/// after those added before. A plugin of an id the person added before is
/// replaced by it, keeping what it keeps and what the person said of it.
///
/// # Errors
///
/// [`WorldPluginError::NotAPlugin`] when `text` makes no plugin,
/// [`WorldPluginError::IdTaken`] when `package`, the world's while it is at
/// hand, comes with a plugin of its id, [`WorldPluginError::NoRoom`] for a
/// ninth, or the store's. A plugin refused writes nothing.
pub fn add_plugin(
    files: &mut dyn LeasedFiles,
    package: Option<&WorldDefinition>,
    text: &str,
) -> Result<Arc<Plugin>, WorldPluginError> {
    let plugin = Plugin::made(text).map_err(WorldPluginError::NotAPlugin)?;
    let mut said = Said::read(files)?;

    judge(&said, package, &plugin)?;
    files.write_text(&file(plugin.id()), text)?;

    if !said.added.contains(plugin.id()) {
        said.added.push(plugin.id().clone());
        said.write(files)?;
    }

    Ok(plugin)
}

/// Removes the plugin of id `id` the person added to the world `files`
/// keep: its place among those added and what the person said of it for
/// every character, then what it keeps, with its rings, and its file. What
/// was said of it goes first, so that a removal a crash cuts short never
/// leaves a plugin listed without its file. The things it left stay, the
/// world's own from then on.
///
/// # Errors
///
/// [`WorldPluginError::ComesWithWorld`] for a plugin of `package`, the
/// world's while it is at hand, [`WorldPluginError::NoPlugin`] for one the
/// person did not add, or the store's.
pub fn remove_plugin(
    files: &mut dyn LeasedFiles,
    package: Option<&WorldDefinition>,
    id: &str,
) -> Result<(), WorldPluginError> {
    if let Some(held) = comes_with(package, id) {
        return Err(WorldPluginError::ComesWithWorld(held.name().to_owned()));
    }

    let mut said = Said::read(files)?;
    let place = said
        .added
        .iter()
        .position(|added| added.as_str() == id)
        .ok_or_else(|| WorldPluginError::NoPlugin(id.to_owned()))?;
    let removed = said.added.remove(place);

    for quiet in said.quiet.values_mut() {
        quiet.retain(|plugin| *plugin != removed);
    }

    said.quiet.retain(|_, quiet| !quiet.is_empty());
    said.write(files)?;
    Kept::remove(files, &removed)?;
    Ok(files.remove(&file(&removed))?)
}

/// Refuses `plugin` when `package`, the world's while it is at hand, comes
/// with a plugin of its id, which nothing adds over, or when it would be a
/// ninth the person added, as `said` says what they added.
fn judge(
    said: &Said,
    package: Option<&WorldDefinition>,
    plugin: &Plugin,
) -> Result<(), WorldPluginError> {
    if let Some(held) = comes_with(package, plugin.id().as_str()) {
        return Err(WorldPluginError::IdTaken(held.name().to_owned()));
    }

    if !said.added.contains(plugin.id()) && said.added.len() >= MOST_ADDED {
        return Err(WorldPluginError::NoRoom);
    }

    Ok(())
}

/// The plugin of id `id` that `package`, the world's while it is at hand,
/// comes with.
fn comes_with<'p>(package: Option<&'p WorldDefinition>, id: &str) -> Option<&'p Arc<Plugin>> {
    package
        .map(WorldDefinition::plugins)
        .unwrap_or_default()
        .iter()
        .find(|plugin| plugin.id().as_str() == id)
}

/// The file of the plugin of id `id` the person added: its text.
fn file(id: &Identifier) -> String {
    format!("plugins/{id}.txt")
}
