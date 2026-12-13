#![forbid(unsafe_code)]

mod descriptor;
mod discovery;
mod folder;
mod offered;
mod package;
mod world;

pub use descriptor::{
    CharacterDefinition, CharacterVersion, ParseCharacterVersionError, ParseDescriptorError,
    Persona, PluginExpectations, TranslationNotes,
};
pub use discovery::{
    Discovery, FindCharacterError, HOME_PACKAGES, HOME_WORLDS, IdTaken, PackageDiagnostic,
    PackageKind, PackageLocation, PackageProblem, Standing, WorldPackages, discover,
    discover_worlds, is_bundled, is_bundled_world, portrait,
};
pub use folder::FolderError;
pub use offered::{OfferedPackage, OfferedPackageError, OfferedWorld};
pub use package::{DESCRIPTION_FOLDER, PACKAGE_DESCRIPTOR, Picture, is_package_file};
pub use world::{ParseWorldError, WORLD_DESCRIPTOR};
