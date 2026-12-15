//! The world a character lives in as the daemon reads it, from the home's
//! files of it whether she runs or not, telling it who lives there now:
//! each character whose settings say so while they switch her on. One
//! switched off lives in none, and time stands still for her there until
//! she is switched on again. Everything a person sees of it;
//! whether she is asleep there, which her heartbeat asks, and when a plugin
//! of it next wakes her, which her actor waits for; her world as her world
//! keeper reads it and writes in it; her needs, as her page reads them; and
//! the person's hand in it, a thing left in a place with a note, a thing
//! removed, whoever it is from, a place removed, her needs switched off or
//! on, the speed one of them grows at, whether a plugin of it may wake her,
//! and a plugin they add from a file, looked at first, or one they added
//! removed. Each is their own act, which asks nobody, made under a lease of
//! the world's files, and each that changed the world says so on the
//! stream, as do a call of hers that changed it, what her keeper wrote of
//! her words, and any read of it that finds something happened there by
//! itself, a look of the daemon's or a turn of hers; the actor of each
//! character who runs hears it too, so that one who lives there reads again
//! when it next wakes her. Nothing tells her: she finds what was left when
//! she is next told what is around her there, and feels her needs as they
//! are.
//!
//! While her translator stands between her and the person, by the rule
//! that says so for their messages, her world is in her language and the
//! person reads it in theirs: what they leave is put into hers before it is
//! left, and a read gives each name they did not write, and what she says
//! she is doing, with their words for it, made in one request when first
//! needed and kept with her world. No model is asked while the world's
//! files are leased.

use std::collections::BTreeMap;
use std::slice;
use std::sync::Arc;

use p02_characters::{CharacterDefinition, Discovery, discover};
use p02_config::{CharacterSettings, HostSettings, WorldHere};
use p02_contracts::{FileStoreBackend, LeasedFiles, RoleModelAdapter, StoreError};
use p02_core::{Calendar, CharacterProfile, LanguageTag, Timestamp, where_they_are};
use p02_plugins::LivingThere;
use p02_shared::{Identifier, error_chain, error_sentence, joined, sentence};
use p02_wire::{
    Event, LeaveThingBody, LeaveThingOutcome, LeaveThingRefusal, Need, NeedSpeed, NeedStep,
    NeedsOutcome, NeedsRefusal, NeedsView, PluginAddOutcome, PluginAddRefusal,
    PluginPreviewOutcome, PluginRemoveOutcome, PluginRemoveRefusal, PluginWakeOutcome,
    PluginWakeRefusal, RemovePlaceOutcome, RemovePlaceRefusal, RemoveThingOutcome,
    RemoveThingRefusal, WorldCharacter, WorldDeed, WorldDoing, WorldEnough, WorldEntry, WorldHand,
    WorldKind, WorldNamed, WorldOutcome, WorldPassage, WorldPlace, WorldPlugin, WorldRefusal,
    WorldThing, WorldView, WorldWords,
};
use p02_world::{
    Deed, Entry, FULL, Hand, Kind, LeaveError, Leaving, LivingWorld, Named, NeedsDefinition,
    NeedsError, NeedsNow, Passage, Plugin, PluginView, RemoveError, RemovePlaceError, Speed, Step,
    Thing, View, WorldDefinition, WorldPluginError, it_may,
};

use crate::character::{plan_sign_in, translator};
use crate::daemon::{Daemon, WeakDaemon, World, blocking};
use crate::history;
use crate::outcome::Changed;
use crate::phone::lease;
use crate::reconcile::settings_now;
use crate::translator::Between;

/// What is said of a file the person picked that is not text.
const NOT_TEXT: &str = "This file is not text, so it holds no plugin.";

/// Why her world was not reached, in a sentence: the daemon knows no such
/// character, she lives in none here or is switched off, or its files
/// failed.
enum Unreached {
    UnknownCharacter(String),
    NoWorld(String),
    Failed(String),
}

/// The world a character lives in, as the daemon reaches it whether she
/// runs or not: her id, the world as her settings say she lives in it, who
/// lives there now, what her package says of her needs, none when it says
/// she has none, the world's files in the home, which her calls to its
/// tools lease too, the language the person chose to read, none for
/// Automatic, her translator, while one stands between her and the person,
/// and the daemon, which hears whatever changed her world.
struct HerWorld {
    id: Identifier,
    world: WorldHere,
    residents: Vec<Identifier>,
    needs: Option<NeedsDefinition>,
    files: Arc<dyn FileStoreBackend>,
    theirs: Option<LanguageTag>,
    translator: Option<WorldTranslator>,
    daemon: Daemon,
}

/// Her translator as her world has it: who it is between, and her
/// settings, which say the model it asks.
struct WorldTranslator {
    between: Between,
    host: HostSettings,
}

/// Who lives in the world of id `id`, in the home of `world`, as the
/// world's plugin asks it: what [`living_in`] says each time; and the
/// daemon, which hears when the world's plugin says it changed.
#[derive(Debug)]
pub(crate) struct Residents {
    pub(crate) world: Arc<World>,
    pub(crate) daemon: WeakDaemon,
    pub(crate) id: Identifier,
}

/// What came of the person's look at her needs, or of their change to them,
/// before it is shown: her world as it then stands, her needs among it, and
/// whether the change changed them; or why not.
enum NeedsLook {
    Seen {
        view: View,
        needs: NeedsNow,
        changed: bool,
    },
    Refused(NeedsOutcome),
}

impl Daemon {
    /// The world `character` lives in as it stands, read from the home's
    /// files of it on the blocking pool under their lease, she at its first
    /// place while she has none there yet; while her translator stands
    /// between her and the person, with their words for what is in it,
    /// those missing made first.
    pub async fn world_of(&self, character: &str) -> WorldOutcome {
        let (her, discovery) = match self.her_world(character).await {
            Ok(found) => found,
            Err(unreached) => return WorldOutcome::from(unreached),
        };
        let read = Arc::clone(&her);
        let view = match blocking(move || read.view()).await {
            Ok(view) => view,
            Err(unreached) => return WorldOutcome::from(unreached),
        };
        let view = self.translated(&her, view).await;

        WorldOutcome::Ok(Box::new(shown(&her, view, &discovery)))
    }

    /// Leaves `thing` in a place of the world `character` lives in, from
    /// the person, in her language: new to her until she is next told what
    /// is there.
    pub async fn leave_thing(&self, character: &str, thing: LeaveThingBody) -> LeaveThingOutcome {
        let her = match self.her_world(character).await {
            Ok((her, _)) => her,
            Err(unreached) => return LeaveThingOutcome::from(unreached),
        };
        let leaving = match leaving(&thing) {
            Ok(leaving) => leaving,
            Err(refused) => return refused,
        };
        let leaving = match &her.translator {
            Some(translator) => match self.in_her_language(translator, leaving).await {
                Ok(leaving) => leaving,
                Err(reason) => return not_translated(&reason),
            },
            None => leaving,
        };
        let place = thing.place;

        her.change(move |her| {
            her.with(
                |living, files, now| match living.leave(files, &place, leaving, now) {
                    Ok(left) => Ok(LeaveThingOutcome::Ok {
                        thing: Box::new(drawn(&left, false, living.plugins())),
                    }),
                    Err(LeaveError::Store(error)) => Err(Unreached::Failed(unreached(&error))),
                    Err(refusal) => Ok(not_left(&refusal)),
                },
            )
        })
        .await
    }

    /// Removes the thing of id `thing` from the world `character` lives
    /// in, wherever it is and whoever it is from.
    pub async fn remove_thing(&self, character: &str, thing: &str) -> RemoveThingOutcome {
        let her = match self.her_world(character).await {
            Ok((her, _)) => her,
            Err(unreached) => return RemoveThingOutcome::from(unreached),
        };
        let thing = thing.to_owned();

        her.change(move |her| {
            her.with(
                |living, files, now| match living.remove(files, &thing, now) {
                    Ok(()) => Ok(RemoveThingOutcome::Ok),
                    Err(RemoveError::Store(error)) => Err(Unreached::Failed(unreached(&error))),
                    Err(refusal @ RemoveError::NoThing { .. }) => Ok(RemoveThingOutcome::Refused {
                        reason: RemoveThingRefusal::UnknownThing,
                        message: sentence(&refusal.to_string()),
                    }),
                },
            )
        })
        .await
    }

    /// Removes the place of id `place` from the world `character` lives
    /// in, with what is in it: one her world does not come with, which
    /// nobody living there is in.
    pub async fn remove_place(&self, character: &str, place: &str) -> RemovePlaceOutcome {
        let (her, discovery) = match self.her_world(character).await {
            Ok(found) => found,
            Err(unreached) => return RemovePlaceOutcome::from(unreached),
        };
        let place = place.to_owned();

        her.change(move |her| {
            her.with(|living, files, now| {
                Ok(
                    match living.remove_place(files, her.world.package.as_ref(), &place, now) {
                        Ok(()) => RemovePlaceOutcome::Ok,
                        Err(refusal) => not_removed(&refusal, &discovery),
                    },
                )
            })
        })
        .await
    }

    /// The needs of `character` as they stand now.
    pub async fn needs_of(&self, character: &str) -> NeedsOutcome {
        self.her_needs(character, |_, _, _| Ok(false)).await
    }

    /// Switches the needs of `character` off, where they stand still, or
    /// on, where they go on from there.
    pub async fn switch_needs(&self, character: &str, on: bool) -> NeedsOutcome {
        self.her_needs(character, move |living, files, now| {
            living.switch_needs(files, on, now).map(|()| true)
        })
        .await
    }

    /// Sets the speed her need of id `need` grows at, `character` being
    /// her, to the speed of id `speed`.
    pub async fn set_need_speed(&self, character: &str, need: &str, speed: &str) -> NeedsOutcome {
        let (need, speed) = (need.to_owned(), speed.to_owned());

        self.her_needs(character, move |living, files, now| {
            living.set_speed(files, &need, &speed, now).map(|()| true)
        })
        .await
    }

    /// Lets `plugin` of the world `character` lives in wake her, or not, as
    /// the person says: kept with her world. While it may not, its rings
    /// still ring when her world is read, and none of them wakes her.
    pub async fn let_plugin_wake(
        &self,
        character: &str,
        plugin: &str,
        allowed: bool,
    ) -> PluginWakeOutcome {
        let her = match self.her_world(character).await {
            Ok((her, _)) => her,
            Err(unreached) => return PluginWakeOutcome::from(unreached),
        };
        let plugin = plugin.to_owned();

        her.change(move |her| {
            her.with(|_, files, _| {
                match p02_world::let_wake(
                    files,
                    her.world.package.as_ref(),
                    &her.id,
                    &plugin,
                    allowed,
                ) {
                    Ok(()) => Ok(PluginWakeOutcome::Ok),
                    Err(WorldPluginError::Store(error)) => {
                        Err(Unreached::Failed(unreached(&error)))
                    }
                    Err(refusal) => Ok(PluginWakeOutcome::Refused {
                        reason: match refusal {
                            WorldPluginError::CannotWake(_) => PluginWakeRefusal::CannotWake,
                            _ => PluginWakeRefusal::UnknownPlugin,
                        },
                        message: sentence(&refusal.to_string()),
                    }),
                }
            })
        })
        .await
    }

    /// What the plugin `file` holds would add to the world `character`
    /// lives in, judged as adding it judges it, with nothing written: what
    /// the plugin is and may do.
    pub async fn preview_plugin(&self, character: &str, file: Vec<u8>) -> PluginPreviewOutcome {
        let her = match self.her_world(character).await {
            Ok((her, _)) => her,
            Err(unreached) => return PluginPreviewOutcome::from(unreached),
        };
        let Ok(text) = String::from_utf8(file) else {
            return PluginPreviewOutcome::Refused {
                reason: PluginAddRefusal::NotAPlugin,
                message: NOT_TEXT.to_owned(),
            };
        };

        blocking(move || -> Result<PluginPreviewOutcome, Unreached> {
            let files =
                lease(her.files.as_ref()).map_err(|error| Unreached::Failed(unreached(&error)))?;

            match p02_world::preview_plugin(files.as_ref(), her.world.package.as_ref(), &text) {
                Ok(plugin) => Ok(PluginPreviewOutcome::Ok {
                    id: plugin.id().clone(),
                    name: plugin.name().to_owned(),
                    summary: plugin.summary().to_owned(),
                    version: plugin.version().to_owned(),
                    icon: plugin.icon().to_owned(),
                    tint: plugin.tint().to_owned(),
                    it_may: it_may(slice::from_ref(&plugin)),
                }),
                Err(WorldPluginError::Store(error)) => Err(Unreached::Failed(unreached(&error))),
                Err(refusal) => Ok(PluginPreviewOutcome::Refused {
                    reason: add_refusal(&refusal),
                    message: sentence(&refusal.to_string()),
                }),
            }
        })
        .await
        .unwrap_or_else(PluginPreviewOutcome::from)
    }

    /// Adds the plugin `file` holds, which nobody read, to the world
    /// `character` lives in, for everyone living there, at the person's own
    /// risk: judged as a preview judges it, and replacing a plugin of its id
    /// they added before, keeping what it keeps.
    pub async fn add_plugin(&self, character: &str, file: Vec<u8>) -> PluginAddOutcome {
        let her = match self.her_world(character).await {
            Ok((her, _)) => her,
            Err(unreached) => return PluginAddOutcome::from(unreached),
        };
        let Ok(text) = String::from_utf8(file) else {
            return PluginAddOutcome::Refused {
                reason: PluginAddRefusal::NotAPlugin,
                message: NOT_TEXT.to_owned(),
            };
        };

        her.change(move |her| {
            her.with(|_, files, _| {
                match p02_world::add_plugin(files, her.world.package.as_ref(), &text) {
                    Ok(plugin) => Ok(PluginAddOutcome::Ok {
                        id: plugin.id().clone(),
                    }),
                    Err(WorldPluginError::Store(error)) => {
                        Err(Unreached::Failed(unreached(&error)))
                    }
                    Err(refusal) => Ok(PluginAddOutcome::Refused {
                        reason: add_refusal(&refusal),
                        message: sentence(&refusal.to_string()),
                    }),
                }
            })
        })
        .await
    }

    /// Removes `plugin`, one the person added, from the world `character`
    /// lives in: what it keeps, with its rings, and what they said of it go
    /// with it, and the things it left stay, the world's own.
    pub async fn remove_plugin(&self, character: &str, plugin: &str) -> PluginRemoveOutcome {
        let her = match self.her_world(character).await {
            Ok((her, _)) => her,
            Err(unreached) => return PluginRemoveOutcome::from(unreached),
        };
        let plugin = plugin.to_owned();

        her.change(move |her| {
            her.with(|_, files, _| {
                match p02_world::remove_plugin(files, her.world.package.as_ref(), &plugin) {
                    Ok(()) => Ok(PluginRemoveOutcome::Ok),
                    Err(WorldPluginError::Store(error)) => {
                        Err(Unreached::Failed(unreached(&error)))
                    }
                    Err(refusal) => Ok(PluginRemoveOutcome::Refused {
                        reason: match refusal {
                            WorldPluginError::ComesWithWorld(_) => {
                                PluginRemoveRefusal::ComesWithWorld
                            }
                            _ => PluginRemoveRefusal::UnknownPlugin,
                        },
                        message: sentence(&refusal.to_string()),
                    }),
                }
            })
        })
        .await
    }

    /// The stream says the world of id `world` changed, so that whatever
    /// shows it reads it again; and the actor of each character who runs
    /// hears it, so that one who lives there reads again when it next wakes
    /// her.
    pub(crate) fn world_changed(&self, world: &Identifier) {
        self.world().events.emit(Event::WorldChanged {
            world: world.clone(),
        });

        for handle in self.handles() {
            handle.world_changed(world);
        }
    }

    /// The world `character` lives in, as the daemon reaches it now, and
    /// the characters the home has, read on the blocking pool.
    async fn her_world(&self, character: &str) -> Result<(Arc<HerWorld>, Discovery), Unreached> {
        let daemon = self.clone();
        let character = character.to_owned();

        blocking(move || {
            let discovery = discover(daemon.world().home.root());
            let her = HerWorld::of(&daemon, &discovery, &character)?;

            Ok((Arc::new(her), discovery))
        })
        .await
    }

    /// The needs of `character` as they stand once `change`, the person's,
    /// is made to them, which says whether it changed them; read as her
    /// world is, with the person's words for what in it has none yet made
    /// first.
    async fn her_needs(
        &self,
        character: &str,
        change: impl FnOnce(
            &mut LivingWorld,
            &mut dyn LeasedFiles,
            &Timestamp,
        ) -> Result<bool, NeedsError>
        + Send
        + 'static,
    ) -> NeedsOutcome {
        let (her, discovery) = match self.her_world(character).await {
            Ok(found) => found,
            Err(unreached) => return NeedsOutcome::from(unreached),
        };
        let looked = Arc::clone(&her)
            .change(move |her| {
                her.with(|living, files, now| {
                    let made = change(living, files, now).and_then(|changed| {
                        Ok((
                            living.needs(files, now)?.ok_or(NeedsError::NoNeeds)?,
                            changed,
                        ))
                    });

                    match made {
                        Ok((needs, changed)) => Ok(NeedsLook::Seen {
                            view: living
                                .view(files, her.theirs.as_ref(), now)
                                .map_err(|error| Unreached::Failed(unreached(&error)))?,
                            needs,
                            changed,
                        }),
                        Err(refusal) => Ok(NeedsLook::Refused(not_set(&refusal))),
                    }
                })
            })
            .await;

        match looked {
            NeedsLook::Seen { view, needs, .. } => {
                let view = self.translated(&her, view).await;

                NeedsOutcome::Ok(Box::new(needs_shown(&her, view, &needs, &discovery)))
            }
            NeedsLook::Refused(refused) => refused,
        }
    }

    /// `leaving` in her language, put into it by `translator` in one
    /// request; or why it could not be, in a sentence.
    async fn in_her_language(
        &self,
        translator: &WorldTranslator,
        leaving: Leaving,
    ) -> Result<Leaving, String> {
        let model = translator.model(self)?;
        let hers = translator
            .between
            .words_for_her(model.as_ref(), &leaving.words())
            .await?;

        leaving
            .in_her_language(hers)
            .map_err(|broken| broken.to_string())
    }

    /// `view` with the person's words for what in it has none yet, while
    /// her translator stands between them: made by it in one request with
    /// no lease held and kept with `her` world, which is then read again;
    /// `view` as it is when they cannot be, which her maintenance note says,
    /// the next read trying again.
    async fn translated(&self, her: &Arc<HerWorld>, view: View) -> View {
        let untranslated: Vec<String> =
            view.untranslated().into_iter().map(str::to_owned).collect();
        let Some(translator) = her.translator.as_ref().filter(|_| !untranslated.is_empty()) else {
            return view;
        };
        let made = match self.words_for_person(her, translator, &untranslated).await {
            Ok(theirs) => {
                let translations: BTreeMap<String, String> =
                    untranslated.into_iter().zip(theirs).collect();
                let kept = Arc::clone(her);

                blocking(move || kept.keep(&translations))
                    .await
                    .map_err(Unreached::said)
            }
            Err(reason) => Err(reason),
        };

        made.unwrap_or_else(|reason| {
            self.note_maintenance(&her.id, translator.between.world_untranslated(&reason));
            view
        })
    }

    /// `words` of `her` world put into the person's language by
    /// `translator`, which reads their newest message as they wrote it
    /// while they read the language it shows; or why they could not be, in
    /// a sentence.
    async fn words_for_person(
        &self,
        her: &HerWorld,
        translator: &WorldTranslator,
        words: &[String],
    ) -> Result<Vec<String>, String> {
        let model = translator.model(self)?;
        let newest = if her.theirs.is_none() {
            let (home, id) = (self.world().home.clone(), her.id.clone());

            blocking(move || history::person_wrote(&home, &id)).await
        } else {
            None
        };
        let words: Vec<&str> = words.iter().map(String::as_str).collect();

        translator
            .between
            .words_for_person(model.as_ref(), &words, newest.as_ref())
            .await
    }
}

/// Whether `character` of `daemon` is asleep in the world she lives in, as
/// it says brought up to now, so one who fell asleep by herself, or woke,
/// is as she is, and the stream says so; no while she has none, or it
/// cannot be read. Read on the calling thread, which waits on the disk.
pub(crate) fn asleep(daemon: &Daemon, character: &Identifier) -> bool {
    in_her_world(daemon, character, |living, _, _| Ok(living.is_asleep())).unwrap_or(false)
}

/// What `work` makes of the world `character` of `daemon` lives in now,
/// read and written as a look of the daemon's and the person's acts are,
/// under one lease of its files on the calling thread, which waits on the
/// disk; or the sentence that says why her world was not reached.
pub(crate) fn in_her_world<T>(
    daemon: &Daemon,
    character: &Identifier,
    work: impl FnOnce(&mut LivingWorld, &mut dyn LeasedFiles, &Timestamp) -> Result<T, StoreError>,
) -> Result<T, String> {
    HerWorld::of(
        daemon,
        &discover(daemon.world().home.root()),
        character.as_str(),
    )
    .and_then(|her| {
        her.with(|living, files, now| {
            work(living, files, now).map_err(|error| Unreached::Failed(unreached(&error)))
        })
    })
    .map_err(Unreached::said)
}

/// When a plugin of `hers`, the world her settings say she lives in, next
/// wakes `her`, as the home of `world` keeps its files: read under their
/// lease on the calling thread, which waits on the disk, running no ring.
///
/// # Errors
///
/// The sentence that says her world could not be read, and what of it
/// waits.
pub(crate) fn next_wake(
    world: &World,
    hers: &WorldHere,
    her: &Identifier,
) -> Result<Option<Timestamp>, String> {
    let files = world.home.world_files(&hers.id);

    lease(files.as_ref())
        .and_then(|files| p02_world::next_wake(files.as_ref(), hers.package.as_ref(), her))
        .map_err(|error| {
            sentence(&format!(
                "her world could not be read, and no plugin of it wakes her until her next turn \
                 ends: {}",
                error_chain(&error)
            ))
        })
}

/// The calendar her dates are told in, `settings` being hers as the home of
/// `world` has them: that of the world they say she lives in, whether they
/// switch her on or not, as its files keep it, made the first time its
/// package says the day it begins, from that day and the person's date
/// today; the person's while they say she lives in none, or in one that
/// says no such day. Read under the lease of the world's files on the
/// calling thread, which waits on the disk.
///
/// # Errors
///
/// The sentence that says why her world could not be reached.
pub(crate) fn calendar_of(
    world: &World,
    settings: Option<&CharacterSettings>,
) -> Result<Calendar, String> {
    let Some(hers) = settings.and_then(CharacterSettings::world) else {
        return Ok(Calendar::THEIRS);
    };
    let files = world.home.world_files(&hers.id);
    let today = Timestamp::now().in_zone(where_they_are()).date();

    lease(files.as_ref())
        .and_then(|mut files| p02_world::calendar(files.as_mut(), hers.package.as_ref(), today))
        .map_err(|error| unreached(&error))
}

/// Where each character the home of `world` has lives now, by her id and
/// the id of her world, as [`lives_in`] says it: what [`moved_out`] is
/// handed before her settings change. Read on the calling thread, which
/// waits on the disk.
pub(crate) fn lodged(world: &World) -> Vec<(Identifier, Identifier)> {
    residences(world, &discover(world.home.root()))
        .map(|(definition, hers)| (definition.profile.id.clone(), hers))
        .collect()
}

/// Each of `lodged`, where the home's characters lived before their
/// settings changed, who lives there no longer as they say it now, lives
/// there no longer from now on, so that none of the time she is away counts
/// for her, and `daemon` hears that world changed. A world whose files fail
/// is passed over: the next read of it finds her gone. Made on the calling
/// thread, which waits on the disk.
pub(crate) fn moved_out(daemon: &Daemon, lodged: &[(Identifier, Identifier)]) {
    let world = daemon.world();
    let still = self::lodged(world);
    let now = Timestamp::now();

    for (her, lived_in) in lodged.iter().filter(|lodging| !still.contains(lodging)) {
        let files = world.home.world_files(lived_in);
        let left = lease(files.as_ref())
            .is_ok_and(|mut files| LivingWorld::left(files.as_mut(), her, &now).unwrap_or(false));

        if left {
            daemon.world_changed(lived_in);
        }
    }
}

/// The characters of `discovery` who live in the world of id `id` now, in
/// the home of `world`, as [`lives_in`] says it. Read on the calling
/// thread, which waits on the disk.
fn living_in(world: &World, discovery: &Discovery, id: &Identifier) -> Vec<CharacterProfile> {
    residences(world, discovery)
        .filter(|(_, hers)| hers == id)
        .map(|(definition, _)| definition.profile.clone())
        .collect()
}

/// Each character of `discovery` who lives in a world now, in the home of
/// `world`, with the id of that world, as [`lives_in`] says it with her
/// settings now.
fn residences<'d>(
    world: &World,
    discovery: &'d Discovery,
) -> impl Iterator<Item = (&'d CharacterDefinition, Identifier)> {
    discovery.characters.iter().filter_map(move |definition| {
        let hers = lives_in(&settings_now(world, definition)?)?.id.clone();

        Some((definition, hers))
    })
}

/// The world a character lives in now, `settings` being hers: the one they
/// say, while they switch her on.
fn lives_in(settings: &CharacterSettings) -> Option<&WorldHere> {
    settings.world().filter(|_| settings.host().enabled)
}

impl LivingThere for Residents {
    fn now(&self) -> Vec<CharacterProfile> {
        living_in(&self.world, &discover(self.world.home.root()), &self.id)
    }

    fn changed(&self) {
        if let Some(daemon) = self.daemon.upgrade() {
            daemon.world_changed(&self.id);
        }
    }
}

impl WorldTranslator {
    /// The model it asks, as her settings have it now, through `daemon`; or
    /// what it needs for one.
    fn model(&self, daemon: &Daemon) -> Result<Arc<dyn RoleModelAdapter>, String> {
        let world = daemon.world();

        translator(
            world,
            &daemon.downgrade(),
            &self.host,
            plan_sign_in(world, &self.host).as_ref(),
        )
    }
}

impl Unreached {
    /// The sentence that says why.
    fn said(self) -> String {
        match self {
            Self::UnknownCharacter(message) | Self::NoWorld(message) | Self::Failed(message) => {
                message
            }
        }
    }
}

impl HerWorld {
    /// The world the character `character` of `discovery` lives in now, in
    /// the home of `daemon`, as [`lives_in`] says it with her settings: one
    /// switched off lives in none, which the refusal says, and settings that
    /// cannot be read say she lives in none, as her start says what is
    /// wrong with them. Her translator stands between her and the person
    /// while her settings say so, by the rule that says so for their
    /// messages.
    fn of(daemon: &Daemon, discovery: &Discovery, character: &str) -> Result<Self, Unreached> {
        let world = daemon.world();
        let definition = discovery
            .find(character)
            .map_err(|error| Unreached::UnknownCharacter(error_sentence(&error)))?;
        let settings = settings_now(world, definition);
        let hers = settings.as_ref().and_then(lives_in).ok_or_else(|| {
            let name = &definition.profile.display_name;

            Unreached::NoWorld(match &settings {
                Some(settings) if !settings.host().enabled => format!("{name} is switched off."),
                _ => format!("{name} has no world."),
            })
        })?;
        let host = settings.as_ref().map(CharacterSettings::host);

        Ok(Self {
            id: definition.profile.id.clone(),
            world: hers.clone(),
            residents: living_in(world, discovery, &hers.id)
                .into_iter()
                .map(|character| character.id)
                .collect(),
            needs: definition.needs.clone(),
            files: world.home.world_files(&hers.id),
            theirs: host.and_then(|host| host.user_language.clone()),
            translator: host.and_then(|host| {
                Some(WorldTranslator {
                    between: Between::of(host, definition.profile.display_name.clone())?,
                    host: host.clone(),
                })
            }),
            daemon: daemon.clone(),
        })
    }

    /// Everything a person sees of her world now, she at its first place
    /// while she has none there yet.
    fn view(&self) -> Result<View, Unreached> {
        self.with(|living, files, now| {
            living
                .view(files, self.theirs.as_ref(), now)
                .map_err(|error| Unreached::Failed(unreached(&error)))
        })
    }

    /// Keeps `translations`, the person's words for what is in her world,
    /// by the words each is for, and reads her world again.
    fn keep(&self, translations: &BTreeMap<String, String>) -> Result<View, Unreached> {
        self.with(|living, files, now| {
            living
                .keep_translations(files, translations, self.theirs.as_ref())
                .and_then(|()| living.view(files, self.theirs.as_ref(), now))
                .map_err(|error| Unreached::Failed(unreached(&error)))
        })
    }

    /// What `work` makes of her world now, read as its files keep it under
    /// their lease, on the calling thread, which waits on the disk. A look
    /// that found something happened there by itself says so on the stream
    /// once the lease is let go, whatever `work` came to.
    fn with<T>(
        &self,
        work: impl FnOnce(&mut LivingWorld, &mut dyn LeasedFiles, &Timestamp) -> Result<T, Unreached>,
    ) -> Result<T, Unreached> {
        let failed = |error: &dyn std::error::Error| Unreached::Failed(unreached(error));
        let now = Timestamp::now();
        let mut files = lease(self.files.as_ref()).map_err(|error| failed(&error))?;
        let mut living = LivingWorld::read(
            files.as_mut(),
            self.world.package.as_ref(),
            &self.id,
            self.needs.as_ref(),
            &self.residents,
            &now,
        )
        .map_err(|error| failed(&error))?;
        let done = work(&mut living, files.as_mut(), &now);

        drop(files);

        if living.happened_by_itself() {
            self.daemon.world_changed(&self.world.id);
        }

        done
    }

    /// What `work` makes of her world on the blocking pool; when it
    /// changed the world, the stream says so, in the same piece of work,
    /// which a caller that stops waiting does not cut in two.
    async fn change<T: Changed + From<Unreached> + Send + 'static>(
        self: Arc<Self>,
        work: impl FnOnce(&Self) -> Result<T, Unreached> + Send + 'static,
    ) -> T {
        blocking(move || {
            let outcome = work(&self).unwrap_or_else(T::from);

            if outcome.changed() {
                self.daemon.world_changed(&self.world.id);
            }

            outcome
        })
        .await
    }
}

/// `her` world as `view` holds it, for a person to see: each character
/// there that `discovery` holds, by her display name, the kinds a thing can
/// be left as, and each name and note, and what she is doing or started,
/// with the person's form of it, their words for it only while her
/// translator stands between them; and its lore, as its package words it,
/// none while no package of it is here.
fn shown(her: &HerWorld, view: View, discovery: &Discovery) -> WorldView {
    let translated = her.translator.is_some();
    let View {
        name,
        translation,
        places,
        characters,
        journal,
        doing_translations,
        plugins,
    } = view;
    let held: Vec<Arc<Plugin>> = plugins
        .iter()
        .map(|shown| Arc::clone(&shown.plugin))
        .collect();
    let doings = if translated {
        doing_translations
    } else {
        BTreeMap::new()
    };
    let places: Vec<WorldPlace> = places
        .into_iter()
        .map(|(place, things)| WorldPlace {
            id: place.id().clone(),
            name: words(
                place.name(),
                None,
                place.translation().filter(|_| translated),
            ),
            icon: place.icon().to_owned(),
            tint: place.tint().to_owned(),
            things: things
                .iter()
                .map(|thing| drawn(thing, translated, &held))
                .collect(),
            comes_with_world: her
                .world
                .package
                .as_ref()
                .is_some_and(|package| package.has_place(place.id())),
        })
        .collect();
    let journal = journal
        .into_iter()
        .map(|line| entry(line, &places, &doings, translated, &held))
        .collect();

    WorldView {
        id: her.world.id.clone(),
        name: words(&name, None, translation.as_deref().filter(|_| translated)),
        places,
        characters: characters
            .into_iter()
            .filter_map(|(id, resident)| {
                let definition = discovery
                    .characters
                    .iter()
                    .find(|definition| definition.profile.id == id)?;

                Some(WorldCharacter {
                    display_name: definition.profile.display_name.clone(),
                    id,
                    place: resident.place,
                    since: resident.since,
                    doing: resident.doing.map(|doing| WorldDoing {
                        what: done(&doing.what, &doings),
                        since: doing.since,
                    }),
                    asleep_since: resident
                        .sleep
                        .filter(|sleep| sleep.asleep)
                        .map(|sleep| sleep.since),
                })
            })
            .collect(),
        journal,
        kinds: Kind::ALL
            .iter()
            .map(|kind| WorldKind {
                id: listed(kind.name()),
                name: kind.display_name().to_owned(),
                icon: kind.icon().to_owned(),
                tint: kind.tint().to_owned(),
                runs_out: kind.runs_out(),
            })
            .collect(),
        plugins: plugins.into_iter().map(plugin_shown).collect(),
        lore: her
            .world
            .package
            .iter()
            .flat_map(WorldDefinition::lore)
            .map(passage_shown)
            .collect(),
    }
}

/// A passage of her world's lore as her page shows it.
fn passage_shown(passage: &Passage) -> WorldPassage {
    WorldPassage {
        name: passage.name().to_owned(),
        title: passage.title().to_owned(),
        words: passage.words().to_vec(),
        text: passage.text().to_owned(),
    }
}

/// A plugin of her world as her page shows it.
fn plugin_shown(shown: PluginView) -> WorldPlugin {
    let PluginView {
        plugin,
        added,
        may_wake,
    } = shown;

    WorldPlugin {
        id: plugin.id().clone(),
        name: plugin.name().to_owned(),
        summary: plugin.summary().to_owned(),
        version: plugin.version().to_owned(),
        icon: plugin.icon().to_owned(),
        tint: plugin.tint().to_owned(),
        it_may: it_may(slice::from_ref(&plugin)),
        wakes: plugin.wakes(),
        may_wake,
        added,
    }
}

/// Her `needs` as the person reads them, with her and the place she is in
/// as `shown` shows `her` world as `view` holds it; each strength and step
/// a whole number from 0 to 100.
fn needs_shown(her: &HerWorld, view: View, needs: &NeedsNow, discovery: &Discovery) -> NeedsView {
    let world = shown(her, view, discovery);
    let herself = world
        .characters
        .into_iter()
        .find(|character| character.id == her.id)
        .expect("she lives in the world read for her, and discovery holds her");
    let place = world
        .places
        .into_iter()
        .find(|place| place.id == herself.place)
        .expect("she is at one of her world's places");

    NeedsView {
        on: needs.on,
        her: herself,
        r#where: place.name,
        needs: needs
            .needs
            .iter()
            .map(|need| Need {
                id: listed(&need.id),
                name: need.name.clone(),
                grows: need.grows.clone(),
                icon: need.icon.clone(),
                tint: need.tint.clone(),
                strength: out_of_a_hundred(need.strength),
                step: listed(need.step.id()),
                speed: listed(need.speed.id()),
            })
            .collect(),
        steps: Step::ALL
            .iter()
            .map(|step| NeedStep {
                id: listed(step.id()),
                name: step.display_name().to_owned(),
                from: out_of_a_hundred(step.from()),
            })
            .collect(),
        speeds: Speed::ALL
            .iter()
            .map(|speed| NeedSpeed {
                id: listed(speed.id()),
                name: speed.display_name().to_owned(),
            })
            .collect(),
    }
}

/// What the person leaves as they wrote it, enough for the number of times
/// they said; or, in the sentence they read, why it is not left.
fn leaving(thing: &LeaveThingBody) -> Result<Leaving, LeaveThingOutcome> {
    let leaving = Leaving::new(
        &thing.name,
        &thing.kind,
        thing.note.as_deref(),
        thing.r#for.as_deref(),
    )
    .map_err(|refusal| not_left(&refusal))?;

    match thing.enough {
        Some(times) => leaving
            .enough_for(times)
            .map_err(|refusal| LeaveThingOutcome::Refused {
                reason: LeaveThingRefusal::InvalidEnough,
                message: sentence(&refusal.to_string()),
            }),
        None => Ok(leaving),
    }
}

/// A thing her world did not take from the person, in the sentence they
/// read; her world's files failing is no refusal.
fn not_left(refusal: &LeaveError) -> LeaveThingOutcome {
    let reason = match refusal {
        LeaveError::NoPlace { .. } => LeaveThingRefusal::UnknownPlace,
        LeaveError::NotLivingThere { .. } => LeaveThingRefusal::NotLivingThere,
        LeaveError::Name => LeaveThingRefusal::InvalidName,
        LeaveError::NoKind { .. } => LeaveThingRefusal::UnknownKind,
        LeaveError::Note => LeaveThingRefusal::InvalidNote,
        LeaveError::NoRoom { .. } => LeaveThingRefusal::NoRoom,
        LeaveError::Store(error) => {
            return LeaveThingOutcome::Failed {
                message: unreached(error),
            };
        }
    };

    LeaveThingOutcome::Refused {
        reason,
        message: sentence(&refusal.to_string()),
    }
}

/// A place her world did not let the person remove, in the sentence they
/// read, which names whoever living there is in it as `discovery` holds
/// her, by her id's words when it holds none of that id; her world's files
/// failing is no refusal.
fn not_removed(refusal: &RemovePlaceError, discovery: &Discovery) -> RemovePlaceOutcome {
    let (reason, said) = match refusal {
        RemovePlaceError::NoPlace { .. } => (RemovePlaceRefusal::UnknownPlace, refusal.to_string()),
        RemovePlaceError::ComesWithWorld { .. } => {
            (RemovePlaceRefusal::ComesWithWorld, refusal.to_string())
        }
        RemovePlaceError::SomeoneThere { place, there } => {
            let names: Vec<String> = there
                .iter()
                .map(|id| {
                    discovery.find(id.as_str()).map_or_else(
                        |_| id.display_name(),
                        |her| her.profile.display_name.to_string(),
                    )
                })
                .collect();
            let verb = if names.len() == 1 { "is" } else { "are" };

            (
                RemovePlaceRefusal::SomeoneThere,
                format!(
                    "{place} cannot be removed while {} {verb} there",
                    joined(&names, "and").unwrap_or_default()
                ),
            )
        }
        RemovePlaceError::Store(error) => {
            return RemovePlaceOutcome::Failed {
                message: unreached(error),
            };
        }
    };

    RemovePlaceOutcome::Refused {
        reason,
        message: sentence(&said),
    }
}

/// A thing not left, since its words could not be put into her language,
/// for `reason`: as the person's line that could not be is refused.
fn not_translated(reason: &str) -> LeaveThingOutcome {
    LeaveThingOutcome::Refused {
        reason: LeaveThingRefusal::NotTranslated,
        message: sentence(&format!(
            "It was not left, because it could not be put into her language: {reason}"
        )),
    }
}

/// Her needs as her world did not show them, or a change to them it did
/// not make, in the sentence the person reads; her world's files failing
/// is no refusal.
fn not_set(refusal: &NeedsError) -> NeedsOutcome {
    let reason = match refusal {
        NeedsError::NoNeeds => NeedsRefusal::NoNeeds,
        NeedsError::NoNeed { .. } => NeedsRefusal::UnknownNeed,
        NeedsError::NoSpeed { .. } => NeedsRefusal::UnknownSpeed,
        NeedsError::Store(error) => {
            return NeedsOutcome::Failed {
                message: unreached(error),
            };
        }
    };

    NeedsOutcome::Refused {
        reason,
        message: sentence(&refusal.to_string()),
    }
}

/// Why a plugin's file is not added to her world, as the wire says it.
fn add_refusal(refusal: &WorldPluginError) -> PluginAddRefusal {
    match refusal {
        WorldPluginError::IdTaken(_) => PluginAddRefusal::ComesWithWorld,
        WorldPluginError::NoRoom => PluginAddRefusal::NoRoom,
        _ => PluginAddRefusal::NotAPlugin,
    }
}

/// `thing` as a person sees it: its name and its note with what they wrote
/// of each, the person's words for its name while `translated`, whom it is
/// from, as [`hand`] gives it among `plugins`, and whom they left it for.
fn drawn(thing: &Thing, translated: bool, plugins: &[Arc<Plugin>]) -> WorldThing {
    WorldThing {
        id: thing.id().to_owned(),
        name: words(
            thing.name(),
            thing.written().name.as_deref(),
            thing.translation().filter(|_| translated),
        ),
        icon: thing.icon().to_owned(),
        tint: thing.tint().to_owned(),
        enough: thing.enough().map(|enough| WorldEnough {
            left: enough.left,
            of: enough.of,
        }),
        from: hand(thing.from(), plugins),
        r#for: thing.for_whom().cloned(),
        came: thing.came().clone(),
        note: thing
            .note()
            .map(|note| words(note, thing.written().note.as_deref(), None)),
        seen: thing.seen().to_vec(),
    }
}

/// A name or a note as the person reads it: `text`, as her world has it,
/// with what they wrote of it, or their words for it unless those are
/// `text` again.
fn words(text: &str, written: Option<&str>, translation: Option<&str>) -> WorldWords {
    WorldWords {
        text: text.to_owned(),
        written: written.map(str::to_owned),
        translation: translation
            .filter(|translation| *translation != text)
            .map(str::to_owned),
    }
}

/// What she said she is doing, or started, as the person reads it: `what`,
/// in her words, with their words for it among `theirs`.
fn done(what: &str, theirs: &BTreeMap<String, String>) -> WorldWords {
    words(what, None, theirs.get(what).map(String::as_str))
}

/// `hand` as a person reads it: a plugin by its id and its name while it is
/// among `plugins`, her world's, and as the world's own once it is not.
fn hand(hand: &Hand, plugins: &[Arc<Plugin>]) -> WorldHand {
    match hand {
        Hand::World => WorldHand::World,
        Hand::Person => WorldHand::Person,
        Hand::Character(id) => WorldHand::Character { id: id.clone() },
        Hand::Plugin(id) => {
            plugins
                .iter()
                .find(|plugin| plugin.id() == id)
                .map_or(WorldHand::World, |plugin| WorldHand::Plugin {
                    id: id.clone(),
                    name: plugin.name().to_owned(),
                })
        }
    }
}

/// A line of the journal as a person sees it: by the names it was written
/// with, each with the person's form it kept of that name, their words for
/// it only while `translated`; or, where it kept none, the person's form of
/// the place or the thing of its id among `places` while it goes by that
/// name; whose deed it was, as [`hand`] gives it among `plugins`; what she
/// started, in her words, with theirs for it among `doings`, on a line that
/// says she did; and whether it was kept from her words.
fn entry(
    entry: Entry,
    places: &[WorldPlace],
    doings: &BTreeMap<String, String>,
    translated: bool,
    plugins: &[Arc<Plugin>],
) -> WorldEntry {
    let place = places
        .iter()
        .find(|place| place.id.as_str() == entry.place.id)
        .map(|place| &place.name);
    let thing = entry.thing.as_ref().and_then(|thing| {
        places
            .iter()
            .flat_map(|place| &place.things)
            .find(|held| held.id == thing.id)
            .map(|held| &held.name)
    });

    WorldEntry {
        when: entry.when,
        who: hand(&entry.who, plugins),
        what: match entry.what {
            Deed::Went => WorldDeed::Went,
            Deed::Made => WorldDeed::Made,
            Deed::Used => WorldDeed::Used,
            Deed::Left => WorldDeed::Left,
            Deed::Removed => WorldDeed::Removed,
            Deed::Started => WorldDeed::Started,
            Deed::WentToSleep => WorldDeed::WentToSleep,
            Deed::FellAsleep => WorldDeed::FellAsleep,
            Deed::WokeUp => WorldDeed::WokeUp,
            Deed::Finished => WorldDeed::Finished,
        },
        place: named(entry.place, place, translated),
        thing: entry
            .thing
            .map(|named_thing| named(named_thing, thing, translated)),
        doing: entry.doing.map(|what| done(&what, doings)),
        kept: entry.kept,
    }
}

/// `named` as a line of the journal gives it: by the name it had then, with
/// the person's form it kept of that name, their words for it only while
/// `translated`; or, where it kept none, that of `now`, its words in the
/// world now, while they are of that name.
fn named(named: Named, now: Option<&WorldWords>, translated: bool) -> WorldNamed {
    let translation = named.translation.filter(|_| translated);
    let (written, translation) = if named.written.is_some() || translation.is_some() {
        (named.written, translation)
    } else {
        now.filter(|now| now.text == named.name)
            .map(|now| (now.written.clone(), now.translation.clone()))
            .unwrap_or_default()
    };

    WorldNamed {
        id: named.id,
        name: words(&named.name, written.as_deref(), translation.as_deref()),
    }
}

/// The id of a kind, a step, a speed or a need, as the wire gives it.
fn listed(id: &str) -> Identifier {
    Identifier::new(id).expect("the id of a kind, a step, a speed or a need is an identifier")
}

/// A strength her world keeps, from 0 to 100000, as the person reads it: a
/// whole number from 0 to 100, rounded down, so that it reads as at least
/// the number of a step just when it is at that step.
fn out_of_a_hundred(strength: u32) -> u32 {
    strength * 100 / FULL
}

/// Why her world could not be reached, in a sentence: `error` and its
/// causes.
fn unreached(error: &dyn std::error::Error) -> String {
    sentence(&format!(
        "her world could not be reached: {}",
        error_chain(error)
    ))
}

impl Changed for LeaveThingOutcome {
    fn changed(&self) -> bool {
        matches!(self, Self::Ok { .. })
    }
}

impl Changed for RemoveThingOutcome {
    fn changed(&self) -> bool {
        matches!(self, Self::Ok)
    }
}

impl Changed for RemovePlaceOutcome {
    fn changed(&self) -> bool {
        matches!(self, Self::Ok)
    }
}

impl Changed for NeedsLook {
    fn changed(&self) -> bool {
        matches!(self, Self::Seen { changed: true, .. })
    }
}

impl Changed for PluginWakeOutcome {
    fn changed(&self) -> bool {
        matches!(self, Self::Ok)
    }
}

impl Changed for PluginAddOutcome {
    fn changed(&self) -> bool {
        matches!(self, Self::Ok { .. })
    }
}

impl Changed for PluginRemoveOutcome {
    fn changed(&self) -> bool {
        matches!(self, Self::Ok)
    }
}

impl From<Unreached> for WorldOutcome {
    fn from(unreached: Unreached) -> Self {
        match unreached {
            Unreached::UnknownCharacter(message) => Self::Refused {
                reason: WorldRefusal::UnknownCharacter,
                message,
            },
            Unreached::NoWorld(message) => Self::Refused {
                reason: WorldRefusal::NoWorld,
                message,
            },
            Unreached::Failed(message) => Self::Failed { message },
        }
    }
}

impl From<Unreached> for LeaveThingOutcome {
    fn from(unreached: Unreached) -> Self {
        match unreached {
            Unreached::UnknownCharacter(message) => Self::Refused {
                reason: LeaveThingRefusal::UnknownCharacter,
                message,
            },
            Unreached::NoWorld(message) => Self::Refused {
                reason: LeaveThingRefusal::NoWorld,
                message,
            },
            Unreached::Failed(message) => Self::Failed { message },
        }
    }
}

impl From<Unreached> for RemoveThingOutcome {
    fn from(unreached: Unreached) -> Self {
        match unreached {
            Unreached::UnknownCharacter(message) => Self::Refused {
                reason: RemoveThingRefusal::UnknownCharacter,
                message,
            },
            Unreached::NoWorld(message) => Self::Refused {
                reason: RemoveThingRefusal::NoWorld,
                message,
            },
            Unreached::Failed(message) => Self::Failed { message },
        }
    }
}

impl From<Unreached> for RemovePlaceOutcome {
    fn from(unreached: Unreached) -> Self {
        match unreached {
            Unreached::UnknownCharacter(message) => Self::Refused {
                reason: RemovePlaceRefusal::UnknownCharacter,
                message,
            },
            Unreached::NoWorld(message) => Self::Refused {
                reason: RemovePlaceRefusal::NoWorld,
                message,
            },
            Unreached::Failed(message) => Self::Failed { message },
        }
    }
}

impl From<Unreached> for PluginWakeOutcome {
    fn from(unreached: Unreached) -> Self {
        match unreached {
            Unreached::UnknownCharacter(message) => Self::Refused {
                reason: PluginWakeRefusal::UnknownCharacter,
                message,
            },
            Unreached::NoWorld(message) => Self::Refused {
                reason: PluginWakeRefusal::NoWorld,
                message,
            },
            Unreached::Failed(message) => Self::Failed { message },
        }
    }
}

impl From<Unreached> for PluginPreviewOutcome {
    fn from(unreached: Unreached) -> Self {
        match unreached {
            Unreached::UnknownCharacter(message) => Self::Refused {
                reason: PluginAddRefusal::UnknownCharacter,
                message,
            },
            Unreached::NoWorld(message) => Self::Refused {
                reason: PluginAddRefusal::NoWorld,
                message,
            },
            Unreached::Failed(message) => Self::Failed { message },
        }
    }
}

impl From<Unreached> for PluginAddOutcome {
    fn from(unreached: Unreached) -> Self {
        match unreached {
            Unreached::UnknownCharacter(message) => Self::Refused {
                reason: PluginAddRefusal::UnknownCharacter,
                message,
            },
            Unreached::NoWorld(message) => Self::Refused {
                reason: PluginAddRefusal::NoWorld,
                message,
            },
            Unreached::Failed(message) => Self::Failed { message },
        }
    }
}

impl From<Unreached> for PluginRemoveOutcome {
    fn from(unreached: Unreached) -> Self {
        match unreached {
            Unreached::UnknownCharacter(message) => Self::Refused {
                reason: PluginRemoveRefusal::UnknownCharacter,
                message,
            },
            Unreached::NoWorld(message) => Self::Refused {
                reason: PluginRemoveRefusal::NoWorld,
                message,
            },
            Unreached::Failed(message) => Self::Failed { message },
        }
    }
}

/// A character who lives in no world has no needs either: the sentence says
/// why she lives in none.
impl From<Unreached> for NeedsOutcome {
    fn from(unreached: Unreached) -> Self {
        match unreached {
            Unreached::UnknownCharacter(message) => Self::Refused {
                reason: NeedsRefusal::UnknownCharacter,
                message,
            },
            Unreached::NoWorld(message) => Self::Refused {
                reason: NeedsRefusal::NoNeeds,
                message,
            },
            Unreached::Failed(message) => Self::Failed { message },
        }
    }
}

impl From<Unreached> for NeedsLook {
    fn from(unreached: Unreached) -> Self {
        Self::Refused(NeedsOutcome::from(unreached))
    }
}
