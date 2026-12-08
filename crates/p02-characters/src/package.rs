//! A character's package, judged from its files whatever holds them: the
//! descriptor that says who she is, her description's files, each one
//! section of it, and her portrait; and which files of her folder are her
//! package's, the one rule its reader and its writer go by. A world
//! package's descriptor is read as hers is.

use std::io;
use std::path::Path;

use p02_shared::PathEntry;

use crate::descriptor::{CharacterDefinition, MAX_DESCRIPTOR_BYTES};
use crate::discovery::{PackageKind, PackageProblem};

/// The file that says who she is, the one every package has.
pub const PACKAGE_DESCRIPTOR: &str = "project02.character.json";

/// The folder of her description's files.
pub const DESCRIPTION_FOLDER: &str = "description";

/// The names her portrait may have: the first her folder holds is hers.
const PORTRAITS: [&str; 4] = [
    "portrait.png",
    "portrait.jpg",
    "portrait.jpeg",
    "portrait.webp",
];

const MAX_DESCRIPTION_FILES: usize = 32;
const MAX_DESCRIPTION_NAME: usize = 64;
const MAX_SECTION_BYTES: usize = 64 * 1024;
pub(crate) const MAX_PORTRAIT_BYTES: usize = 2 * 1024 * 1024;

/// Whether `name`, a path in her folder with `/` between a folder and what
/// it holds, is one of her package's files: her descriptor, one of her
/// portrait's names, or what `description/` holds but a name beginning with
/// a dot, which a file manager leaves in a folder a person opens. Anything
/// else her folder holds is the person's.
#[must_use]
pub fn is_package_file(name: &str) -> bool {
    name == PACKAGE_DESCRIPTOR
        || PORTRAITS.contains(&name)
        || name
            .strip_prefix(DESCRIPTION_FOLDER)
            .and_then(|inside| inside.strip_prefix('/'))
            .is_some_and(|file| !file.is_empty() && !file.contains('/') && !file.starts_with('.'))
}

/// What holds a package's files, each named by its path in the package's
/// folder with `/` between a folder and what it holds.
pub(crate) trait PackageFiles {
    /// What is at `name`; a link there is not followed.
    fn entry(&self, name: &str) -> PathEntry;

    /// The entries of the folder at `name`, each by its own name.
    fn list(&self, name: &str) -> io::Result<Vec<(String, PathEntry)>>;

    /// The file at `name`, up to its first `limit` bytes.
    fn read(&self, name: &str, limit: usize) -> io::Result<Vec<u8>>;
}

/// The character a package's files make, or the first rule they break:
/// her descriptor, a file of her folder and never a link, read only far
/// enough to tell it is too large; then her description's files. Her
/// portrait is the first of its names her folder holds as a file, and no
/// byte of it is read.
pub(crate) fn judge(files: &impl PackageFiles) -> Result<CharacterDefinition, PackageProblem> {
    let bytes = descriptor(
        files,
        PACKAGE_DESCRIPTOR,
        MAX_DESCRIPTOR_BYTES,
        PackageKind::Character,
    )?;
    let definition = CharacterDefinition::read_descriptor(&bytes)?;
    let definition = definition.with_description(description(files)?)?;

    Ok(CharacterDefinition {
        portrait: PORTRAITS
            .into_iter()
            .find(|name| matches!(files.entry(name), PathEntry::File)),
        ..definition
    })
}

/// The bytes of the descriptor at `name` among `files`, a package of
/// `kind`: a file and never a link, read only far enough to tell it weighs
/// more than `limit`.
pub(crate) fn descriptor(
    files: &impl PackageFiles,
    name: &str,
    limit: usize,
    kind: PackageKind,
) -> Result<Vec<u8>, PackageProblem> {
    match files.entry(name) {
        PathEntry::File => files
            .read(name, limit + 1)
            .map_err(|error| PackageProblem::UnreadableDescriptor(kind, error)),
        PathEntry::Unreadable(error) => Err(PackageProblem::UnreadableDescriptor(kind, error)),
        PathEntry::Absent | PathEntry::Directory | PathEntry::Link | PathEntry::Other => {
            Err(PackageProblem::DescriptorNotAFile(kind))
        }
    }
}

/// The sections her description's files hold, in the order of their names
/// by their bytes; none when her folder has no `description/`.
fn description(files: &impl PackageFiles) -> Result<Vec<String>, DescriptionError> {
    match files.entry(DESCRIPTION_FOLDER) {
        PathEntry::Directory => {}
        PathEntry::Absent => return Ok(Vec::new()),
        PathEntry::Unreadable(error) => return Err(DescriptionError::UnreadableFolder(error)),
        PathEntry::File | PathEntry::Link | PathEntry::Other => {
            return Err(DescriptionError::NotAFolder);
        }
    }

    let mut entries = files
        .list(DESCRIPTION_FOLDER)
        .map_err(DescriptionError::UnreadableFolder)?;

    entries.retain(|(name, _)| is_package_file(&in_description(name)));
    entries.sort_by(|(left, _), (right, _)| left.cmp(right));

    let named = entries
        .into_iter()
        .map(|(name, entry)| {
            let file = in_description(&name);

            match entry {
                PathEntry::File if is_description_name(&name) => Ok(file),
                PathEntry::Unreadable(error) => Err(DescriptionError::Unreadable(file, error)),
                _ => Err(DescriptionError::NotADescriptionFile(file)),
            }
        })
        .collect::<Result<Vec<_>, _>>()?;

    if named.len() > MAX_DESCRIPTION_FILES {
        return Err(DescriptionError::TooManyFiles);
    }

    named.into_iter().map(|file| section(files, file)).collect()
}

/// The path in her folder of `name`, an entry of `description/`.
fn in_description(name: &str) -> String {
    format!("{DESCRIPTION_FOLDER}/{name}")
}

/// Whether `name`, which does not begin with a dot, is a description
/// file's: at most 64 of the ASCII letters, digits, `-`, `_` and `.`,
/// ending in `.md` in any case.
fn is_description_name(name: &str) -> bool {
    name.len() <= MAX_DESCRIPTION_NAME
        && Path::new(name)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("md"))
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
}

/// The section description file `file` holds: its text, without the white
/// space at its two ends.
fn section(files: &impl PackageFiles, file: String) -> Result<String, DescriptionError> {
    let bytes = match files.read(&file, MAX_SECTION_BYTES + 1) {
        Ok(bytes) if bytes.len() > MAX_SECTION_BYTES => {
            return Err(DescriptionError::TooLarge(file));
        }
        Ok(bytes) => bytes,
        Err(error) => return Err(DescriptionError::Unreadable(file, error)),
    };
    let Ok(text) = String::from_utf8(bytes) else {
        return Err(DescriptionError::NotText(file));
    };
    let section = text.trim();

    if section.is_empty() {
        return Err(DescriptionError::Blank(file));
    }

    Ok(section.to_owned())
}

/// Why her description's files do not make her description, each naming
/// the entry of her folder at fault by its path there.
#[derive(Debug, thiserror::Error)]
pub enum DescriptionError {
    #[error("character package description must be a folder")]
    NotAFolder,
    #[error("character package description could not be read")]
    UnreadableFolder(#[source] io::Error),
    #[error(
        "character package {0} must be a file named with 1 to 64 ASCII letters, digits, '-', '_' \
         or '.', ending in .md"
    )]
    NotADescriptionFile(String),
    #[error("character package description must hold 32 description files at most")]
    TooManyFiles,
    #[error("character package {0} could not be read")]
    Unreadable(String, #[source] io::Error),
    #[error("character package {0} exceeds the size limit of 64 KiB")]
    TooLarge(String),
    #[error("character package {0} must be UTF-8 text")]
    NotText(String),
    #[error("character package {0} must not be blank")]
    Blank(String),
}

impl DescriptionError {
    /// The entry of her folder at fault, by its path there.
    pub(crate) fn file(&self) -> &str {
        match self {
            Self::NotAFolder | Self::UnreadableFolder(_) | Self::TooManyFiles => DESCRIPTION_FOLDER,
            Self::NotADescriptionFile(file)
            | Self::Unreadable(file, _)
            | Self::TooLarge(file)
            | Self::NotText(file)
            | Self::Blank(file) => file,
        }
    }

    /// The rule broken, in plain words naming the entry at fault, for a
    /// person who chose the file rather than wrote it.
    #[must_use]
    pub fn plainly(&self) -> String {
        let file = self.file();

        match self {
            Self::NotAFolder => format!("This file's {file} is not a folder."),
            Self::UnreadableFolder(_) | Self::Unreadable(..) => {
                format!("This file's {file} cannot be read.")
            }
            Self::NotADescriptionFile(_) => {
                format!("This file's {file} is not a description file the app can read.")
            }
            Self::TooManyFiles => format!("This file's {file} has more than 32 files."),
            Self::TooLarge(_) => format!(
                "This file's {file} is too large to be part of the character's description."
            ),
            Self::NotText(_) => format!("This file's {file} is not text."),
            Self::Blank(_) => format!("This file's {file} is empty."),
        }
    }
}

/// A picture: its bytes, and the media type they are by their first bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub media_type: &'static str,
    pub bytes: Vec<u8>,
}

impl Picture {
    /// The picture `bytes` are: none when they are not a PNG, a JPEG or a
    /// WebP by their first bytes.
    pub(crate) fn of(bytes: Vec<u8>) -> Option<Self> {
        Some(Self {
            media_type: media_type(&bytes)?,
            bytes,
        })
    }
}

/// The picture of her portrait at `name`, read now: none when it is not a
/// PNG, a JPEG or a WebP by its first bytes, is larger than 2 MiB, or
/// cannot be read.
pub(crate) fn picture(files: &impl PackageFiles, name: &str) -> Option<Picture> {
    files
        .read(name, MAX_PORTRAIT_BYTES + 1)
        .ok()
        .filter(|bytes| bytes.len() <= MAX_PORTRAIT_BYTES)
        .and_then(Picture::of)
}

/// The media type of a picture a portrait may be, by its first bytes.
fn media_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        Some("image/jpeg")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP".as_slice()) {
        Some("image/webp")
    } else {
        None
    }
}
