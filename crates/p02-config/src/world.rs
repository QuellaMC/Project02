use p02_characters::{CharacterDefinition, WorldPackages, discover_worlds};
use p02_shared::Identifier;
use p02_store::Home;
use p02_world::WorldDefinition;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldHere {
    pub id: Identifier,
    pub package: Option<WorldDefinition>,
}

#[derive(Debug)]
pub(crate) struct LivesIn {
    pub(crate) named: Identifier,
    pub(crate) id: Identifier,
    pub(crate) here: Option<WorldHere>,
    pub(crate) choices: Vec<(Identifier, String)>,
}

impl LivesIn {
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

#[must_use]
pub fn world_here(home: &Home, id: &Identifier) -> Option<WorldHere> {
    here(home, &discover_worlds(home.root()), id)
}

fn here(home: &Home, packages: &WorldPackages, id: &Identifier) -> Option<WorldHere> {
    let package = packages.find(id).cloned();

    (package.is_some() || home.keeps_world(id)).then(|| WorldHere {
        id: id.clone(),
        package,
    })
}
