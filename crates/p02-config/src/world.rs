//! Where a character lives: the world her Lives In names, or else the one
//! her package names, when it is here.

use p02_characters::{CharacterDefinition, WorldPackages, discover_worlds};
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

/// Where a character whose package names a world lives, as her settings
/// and the home have it: the world her package names; the one she lives
/// in, which her Lives In names, or else that one; it as the home has it,
/// when it is here; and the worlds she can be given, each with its name:
/// the world packages here, in their order, and then the one she lives in,
/// by its id, while the home keeps it with no package here.
#[derive(Debug)]
pub(crate) struct LivesIn {
    pub(crate) named: Identifier,
    pub(crate) id: Identifier,
    pub(crate) here: Option<WorldHere>,
    pub(crate) choices: Vec<(Identifier, String)>,
}

impl LivesIn {
    /// Where `character` lives in `home`, her Lives In naming `chosen`
    /// when it names a world: none when her package names none, whatever
    /// her Lives In says.
    pub(crate) fn of(
        home: &Home,
        character: &CharacterDefinition,
        chosen: Option<Identifier>,
    ) -> Option<Self> {
        let named = character.world.clone()?;
        let id = chosen.unwrap_or_else(|| named.clone());
        let packages = discover_worlds(home.root());
        let here = here(home, &packages, &id);
        let mut choices: Vec<(Identifier, String)> = packages
            .worlds
            .iter()
            .map(|world| (world.id().clone(), world.name().as_str().to_owned()))
            .collect();

        if here.as_ref().is_some_and(|here| here.package.is_none()) {
            choices.push((id.clone(), id.to_string()));
        }

        Some(Self {
            named,
            id,
            here,
            choices,
        })
    }
}

/// The world of id `id` as `home` has it: none when neither its living
/// world nor a package of it is here.
#[must_use]
pub fn world_here(home: &Home, id: &Identifier) -> Option<WorldHere> {
    here(home, &discover_worlds(home.root()), id)
}

/// The world of id `id` as `home` has it, `packages` being the world
/// packages here.
fn here(home: &Home, packages: &WorldPackages, id: &Identifier) -> Option<WorldHere> {
    let package = packages.find(id).cloned();

    (package.is_some() || home.keeps_world(id)).then(|| WorldHere {
        id: id.clone(),
        package,
    })
}
