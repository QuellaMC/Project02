//! A character added from a file, updated or removed while the daemon runs:
//! her file judged as discovery would publish it, her package written or
//! removed in the home under the locks of her settings, and then the change
//! of the roster announced and reconciled as a settings change is.

use std::sync::Arc;

use p02_characters::{CharacterDefinition, OfferedPackage, Standing, discover, is_bundled};
use p02_config::{WorldHere, world_here};
use p02_shared::{Identifier, error_sentence};
use p02_store::CharacterData;
use p02_wire::{
    AddCharacterOutcome, AddCharacterRefusal, CharacterFeature, CharacterInstalled,
    CharacterPreviewOutcome, CharacterPreviewRefusal, PlacePreview, PluginPreview,
    RemoveCharacterOutcome, RemoveCharacterRefusal, WorldPreview, WorldStanding,
};
use p02_world::{WORLD_PLUGIN, WorldDefinition, it_may};

use crate::character::CharacterHandle;
use crate::daemon::{Daemon, Plugin, World, blocking};
use crate::outcome::{storage_failure, wire_portrait};

impl Daemon {
    /// Who the character file `file` holds, her folder zipped or her
    /// descriptor alone, where she would live and what adding her would
    /// do, judged as an add judges it. Nothing is written, and no world is
    /// read but its package.
    pub async fn preview_character(&self, file: Vec<u8>) -> CharacterPreviewOutcome {
        let world = Arc::clone(self.world());

        blocking(move || preview(&world, &file)).await
    }

    /// Adds the character the file `file` holds, or updates her when her
    /// package is installed: judged afresh, never by an earlier preview,
    /// and her package written whole as the file holds it, so that the
    /// package on disk is one discovery publishes. Once it lands, health
    /// goes to every surface and a reconcile pass starts her as any enabled
    /// character, a running one updated stopped first, so she starts again
    /// from her new package; a write that failed is followed by both too,
    /// since it may have taken her descriptor. On the blocking pool, so a
    /// caller that stops waiting leaves nothing of it undone.
    pub async fn add_character(&self, file: Vec<u8>) -> AddCharacterOutcome {
        let daemon = self.clone();

        blocking(move || daemon.add_now(&file)).await
    }

    /// Removes the package of `character`, a character a person added: her
    /// package's files, and her folder when nothing of the person's is left
    /// in it. Her data stays, so adding her again brings back her chats,
    /// her memories and her settings. Once it lands, health goes to every
    /// surface and a reconcile pass stops her if she runs.
    pub async fn remove_character(&self, character: &str) -> RemoveCharacterOutcome {
        let daemon = self.clone();
        let character = character.to_owned();

        blocking(move || daemon.remove_now(&character)).await
    }

    fn add_now(&self, file: &[u8]) -> AddCharacterOutcome {
        let refused = |reason, message| AddCharacterOutcome::Refused { reason, message };
        let world = self.world();
        let offered = match offered(file) {
            Ok(offered) => offered,
            Err(message) => return refused(AddCharacterRefusal::Invalid, message),
        };
        let id = offered.character.profile.id.clone();
        let added = world
            .home
            .with_package(
                &id,
                world.durations.settings_lock,
                |package| match standing(world, &offered.character) {
                    Err(message) => refused(AddCharacterRefusal::Invalid, message),
                    Ok(Standing::BuiltIn) => refused(
                        AddCharacterRefusal::BuiltIn,
                        "This character comes with the app, so a file cannot add or change her."
                            .to_owned(),
                    ),
                    Ok(standing) => match package.write(&offered) {
                        Ok(()) if standing == Standing::New => AddCharacterOutcome::Added {
                            character_id: id.clone(),
                        },
                        Ok(()) => AddCharacterOutcome::Updated {
                            character_id: id.clone(),
                        },
                        Err(error) => AddCharacterOutcome::Failed(storage_failure(&error)),
                    },
                },
            )
            .unwrap_or_else(|error| AddCharacterOutcome::Failed(storage_failure(&error)));

        match added {
            // A write that failed may have taken her descriptor with it, so
            // the roster is told as the disk now holds it.
            AddCharacterOutcome::Added { .. } | AddCharacterOutcome::Failed(_) => {
                self.roster_changed(None);
            }
            AddCharacterOutcome::Updated { .. } => self.roster_changed(self.live(&id)),
            AddCharacterOutcome::Refused { .. } => {}
        }

        added
    }

    fn remove_now(&self, character: &str) -> RemoveCharacterOutcome {
        let refused = |reason, message| RemoveCharacterOutcome::Refused { reason, message };
        let unknown = || {
            refused(
                RemoveCharacterRefusal::UnknownCharacter,
                format!("No character \"{character}\" is here to remove."),
            )
        };
        let world = self.world();
        let Ok(id) = Identifier::new(character) else {
            return unknown();
        };
        let removed = world
            .home
            .with_package(&id, world.durations.settings_lock, |package| {
                if discover(world.home.root()).find(id.as_str()).is_err() {
                    unknown()
                } else if is_bundled(&id) {
                    refused(
                        RemoveCharacterRefusal::BuiltIn,
                        "This character comes with the app, so she cannot be removed. Switch \
                         her off in her settings instead."
                            .to_owned(),
                    )
                } else {
                    match package.remove() {
                        Ok(()) => RemoveCharacterOutcome::Removed,
                        Err(error) => RemoveCharacterOutcome::Failed(storage_failure(&error)),
                    }
                }
            })
            .unwrap_or_else(|error| RemoveCharacterOutcome::Failed(storage_failure(&error)));

        if matches!(removed, RemoveCharacterOutcome::Removed) {
            self.roster_changed(None);
        }

        removed
    }

    /// Health as it now stands to every surface, and a reconcile pass
    /// behind the answer, on a task of its own, `restarted` stopped first
    /// so that the pass starts her again: the turn in flight finishes, and
    /// the lines behind it wait for her new start. It waits on the disk.
    fn roster_changed(&self, restarted: Option<Arc<CharacterHandle>>) {
        let daemon = self.clone();

        self.announce_health();
        tokio::spawn(async move {
            if let Some(handle) = restarted {
                handle.stop().await;
            }

            daemon.reconcile().await;
        });
    }
}

fn preview(world: &World, file: &[u8]) -> CharacterPreviewOutcome {
    let refused = |message| CharacterPreviewOutcome::Refused {
        reason: CharacterPreviewRefusal::Invalid,
        message,
    };
    let offered = match offered(file) {
        Ok(offered) => offered,
        Err(message) => return refused(message),
    };
    let portrait = offered.portrait().map(wire_portrait);
    let lives_in = world_preview(world, &offered);
    let worldless = lives_in
        .as_ref()
        .is_some_and(|lives_in| matches!(lives_in.standing, WorldStanding::NotHere { .. }));
    let character = offered.character;
    let installed = match standing(world, &character) {
        Ok(Standing::New) => CharacterInstalled::None,
        Ok(Standing::Same) => CharacterInstalled::Same,
        Ok(Standing::OtherVersion) => CharacterInstalled::OtherVersion,
        Ok(Standing::BuiltIn) => CharacterInstalled::BuiltIn,
        Err(message) => return refused(message),
    };

    CharacterPreviewOutcome::Ok {
        has_data: CharacterData::exists(&world.home, &character.profile.id),
        comes_with: comes_with(world, &character, worldless),
        id: character.profile.id,
        display_name: character.profile.display_name,
        version: character.version.to_string(),
        about: character.about,
        installed,
        portrait,
        world: lives_in.map(Box::new),
    }
}

/// The world the character `offered` holds would live in, as far as her
/// file or the home knows it, with its places, its plugins and what they
/// may do, and the titles of its lore; and how it stands: here already when
/// a package of it is, whatever her file brings, which is then never
/// written; else coming with her when her file brings it; else here when
/// its living world is; else not here. None when her file names no world.
fn world_preview(world: &World, offered: &OfferedPackage) -> Option<WorldPreview> {
    let id = offered.character.world.clone()?;
    let brought = offered.world.as_ref().map(|brought| &brought.definition);
    let (standing, known) = match (world_here(&world.home, &id), brought) {
        (
            Some(WorldHere {
                package: Some(package),
                ..
            }),
            _,
        ) => (WorldStanding::AlreadyHere, Some(package)),
        (_, Some(brought)) => (WorldStanding::ComesWithHer, Some(brought.clone())),
        (Some(_), None) => (WorldStanding::AlreadyHere, None),
        (None, None) => (
            WorldStanding::NotHere {
                message: format!(
                    "Her world \"{id}\" is not here, and this file does not bring it, so she will \
                     run without one."
                ),
            },
            None,
        ),
    };

    Some(WorldPreview {
        name: known
            .as_ref()
            .map_or_else(|| id.to_string(), |known| known.name().as_str().to_owned()),
        places: known
            .iter()
            .flat_map(WorldDefinition::places)
            .map(|place| PlacePreview {
                name: place.name().to_owned(),
                icon: place.icon().to_owned(),
                tint: place.tint().to_owned(),
            })
            .collect(),
        plugins: known
            .iter()
            .flat_map(WorldDefinition::plugins)
            .map(|plugin| PluginPreview {
                name: plugin.name().to_owned(),
                icon: plugin.icon().to_owned(),
                tint: plugin.tint().to_owned(),
            })
            .collect(),
        plugins_may: known
            .as_ref()
            .map(|known| it_may(known.plugins()))
            .unwrap_or_default(),
        lore: known
            .iter()
            .flat_map(WorldDefinition::lore)
            .map(|passage| passage.title().to_owned())
            .collect(),
        id,
        standing,
    })
}

/// The package the character file `file` holds, or the rule it breaks in
/// plain words.
fn offered(file: &[u8]) -> Result<OfferedPackage, String> {
    OfferedPackage::read(file).map_err(|error| error.plainly())
}

/// Where `character` would stand among the home's packages as the disk
/// holds them now, or why she would not be published from her folder.
fn standing(world: &World, character: &CharacterDefinition) -> Result<Standing, String> {
    discover(world.home.root())
        .standing(character)
        .map_err(|taken| error_sentence(&taken))
}

/// What `character` would start with: each plugin of this build that is on
/// by default or that her package switches on, in the plugin list's order,
/// by the name a page shows, but the world's while she would live in no
/// world, `worldless`; then, by id, each one it switches on that this build
/// does not have.
fn comes_with(
    world: &World,
    character: &CharacterDefinition,
    worldless: bool,
) -> Vec<CharacterFeature> {
    let asked = character.expected_plugins();
    let mut features: Vec<CharacterFeature> = world
        .plugins
        .iter()
        .map(Plugin::manifest)
        .filter(|manifest| manifest.activation().default_enabled() || asked.contains(manifest.id()))
        .filter(|manifest| !(worldless && manifest.id().as_str() == WORLD_PLUGIN))
        .map(|manifest| CharacterFeature::Plugin {
            id: manifest.id().clone(),
            display_name: manifest.display_name().to_owned(),
        })
        .collect();

    for id in &asked {
        let unknown = CharacterFeature::Unknown { id: id.clone() };

        if world.plugin(id).is_none() && !features.contains(&unknown) {
            features.push(unknown);
        }
    }

    features
}
