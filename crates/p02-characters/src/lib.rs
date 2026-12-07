#![forbid(unsafe_code)]

mod descriptor;
mod discovery;
mod package;

pub use descriptor::{
    CharacterDefinition, CharacterVersion, ParseCharacterVersionError, ParseDescriptorError,
    Persona, PluginExpectations, TranslationNotes,
};
pub use discovery::{
    Discovery, FindCharacterError, HOME_PACKAGES, IdTaken, PackageDiagnostic, PackageLocation,
    PackageProblem, Standing, discover, is_bundled, portrait,
};
pub use package::{DescriptionError, PACKAGE_DESCRIPTOR, Picture};
