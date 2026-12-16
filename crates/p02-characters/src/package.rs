use std::io;

use p02_shared::{PathEntry, left_by_another_program};

use crate::descriptor::{CharacterDefinition, MAX_DESCRIPTOR_BYTES};
use crate::discovery::{PackageKind, PackageProblem};
use crate::folder::{FolderFile, FolderRule, folder_files};

pub const PACKAGE_DESCRIPTOR: &str = "project02.character.json";

pub const DESCRIPTION_FOLDER: &str = "description";

const PORTRAITS: [&str; 4] = [
    "portrait.png",
    "portrait.jpg",
    "portrait.jpeg",
    "portrait.webp",
];

pub(crate) const MAX_PORTRAIT_BYTES: usize = 2 * 1024 * 1024;

static DESCRIPTION: FolderRule = FolderRule {
    kind: PackageKind::Character,
    ending: "md",
    most: 32,
    most_bytes: 64 * 1024,
    called: "description",
    too_large_to_be: "part of the character's description",
};

#[must_use]
pub fn is_package_file(name: &str) -> bool {
    name == PACKAGE_DESCRIPTOR
        || PORTRAITS.contains(&name)
        || name
            .strip_prefix(DESCRIPTION_FOLDER)
            .and_then(|inside| inside.strip_prefix('/'))
            .is_some_and(|file| {
                !file.is_empty() && !file.contains('/') && !left_by_another_program(file.as_ref())
            })
}

pub(crate) trait PackageFiles {
    /// A link at `name` is not followed.
    fn entry(&self, name: &str) -> PathEntry;

    fn list(&self, name: &str) -> io::Result<Vec<(String, PathEntry)>>;

    fn read(&self, name: &str, limit: usize) -> io::Result<Vec<u8>>;
}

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub media_type: &'static str,
    pub bytes: Vec<u8>,
}

impl Picture {
    pub(crate) fn of(bytes: Vec<u8>) -> Option<Self> {
        Some(Self {
            media_type: media_type(&bytes)?,
            bytes,
        })
    }
}

pub(crate) fn picture(files: &impl PackageFiles, name: &str) -> Option<Picture> {
    files
        .read(name, MAX_PORTRAIT_BYTES + 1)
        .ok()
        .filter(|bytes| bytes.len() <= MAX_PORTRAIT_BYTES)
        .and_then(Picture::of)
}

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
