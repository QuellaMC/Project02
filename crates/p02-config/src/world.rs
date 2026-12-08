//! Where a character lives: the world her package names, when it is here.

use p02_characters::{CharacterDefinition, discover_worlds};
use p02_shared::Identifier;
use p02_store::Home;
use p02_world::WorldDefinition;

/// The world a character lives in, as the home has it: its id, which names
/// its files there, and its package when one is here, which its living
/// world is made from the first time it is read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldHere {
    pub id: Identifier,
    pub package: Option<WorldDefinition>,
}

/// The world `character` lives in, in `home`: the one her package names,
/// when its living world is there or a package of it is here to make it
/// from; none when her package names none, or the one it names is neither.
#[must_use]
pub fn lives_in(home: &Home, character: &CharacterDefinition) -> Option<WorldHere> {
    let id = character.world.as_ref()?;
    let package = discover_worlds(home.root()).find(id).cloned();

    (package.is_some() || home.keeps_world(id)).then(|| WorldHere {
        id: id.clone(),
        package,
    })
}
