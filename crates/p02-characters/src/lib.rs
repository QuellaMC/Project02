#![forbid(unsafe_code)]

mod descriptor;
mod discovery;
mod offered;
mod package;

pub use descriptor::{
    CharacterDefinition, CharacterVersion, ParseCharacterVersionError, ParseDescriptorError,
    Persona, PluginExpectations, TranslationNotes,
};
pub use discovery::{
    Discovery, FindCharacterError, HOME_PACKAGES, IdTaken, PackageDiagnostic, PackageLocation,
    PackageProblem, Standing, discover, is_bundled, portrait,
};
pub use offered::{OfferedPackage, OfferedPackageError};
pub use package::{
    DESCRIPTION_FOLDER, DescriptionError, PACKAGE_DESCRIPTOR, Picture, is_package_file,
};
