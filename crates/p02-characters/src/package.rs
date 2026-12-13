//! A character's package, judged from its files whatever holds them: the
//! descriptor that says who she is, her description's files, each one
//! section of it, and her portrait; and which files of her folder are her
//! package's, the one rule its reader and its writer go by. A world
//! package's descriptor is read as hers is.

use std::io;

use p02_shared::PathEntry;

use crate::descriptor::{CharacterDefinition, MAX_DESCRIPTOR_BYTES};
use crate::discovery::{PackageKind, PackageProblem};
use crate::folder::{FolderFile, FolderRule, folder_files, is_passed_over};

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

pub(crate) const MAX_PORTRAIT_BYTES: usize = 2 * 1024 * 1024;

/// Her description's folder: `.md` files, 32 at most, of 64 KiB each at
/// most, each one section of it.
static DESCRIPTION: FolderRule = FolderRule {
    kind: PackageKind::Character,
    ending: "md",
    most: 32,
    most_bytes: 64 * 1024,
    called: "description",
    too_large_to_be: "part of the character's description",
};

/// Whether `name`, a path in her folder with `/` between a folder and what
/// it holds, is one of her package's files: her descriptor, one of her
/// portrait's names, or what `description/` holds but the names its reader
/// passes over, those beginning with a dot. Anything else her folder holds
/// is the person's.
#[must_use]
pub fn is_package_file(name: &str) -> bool {
    name == PACKAGE_DESCRIPTOR
        || PORTRAITS.contains(&name)
        || name
            .strip_prefix(DESCRIPTION_FOLDER)
            .and_then(|inside| inside.strip_prefix('/'))
            .is_some_and(|file| !file.is_empty() && !file.contains('/') && !is_passed_over(file))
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
/// by their bytes, each without the white space at its two ends and never
/// blank; none when her folder has no `description/`.
fn description(files: &impl PackageFiles) -> Result<Vec<String>, PackageProblem> {
    folder_files(files, DESCRIPTION_FOLDER, &DESCRIPTION)?
        .map(|file| {
            let FolderFile { path, text, .. } = file?;
            let section = text.trim();

            if section.is_empty() {
                return Err(PackageProblem::BlankSection(path));
            }

            Ok(section.to_owned())
        })
        .collect()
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
