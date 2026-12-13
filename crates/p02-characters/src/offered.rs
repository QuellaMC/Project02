//! A package a person offers from a file: her folder zipped, which is the
//! third holder of a package's files, or her descriptor alone. It is judged
//! in memory as a folder of the home is, and kept as it was judged, to be
//! written to her folder; a zip may bring the world she lives in beside
//! it, with its plugins and its lore, judged as a world's package is and
//! kept as it was judged, to be written among the home's.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Cursor, Read as _};

use p02_shared::{Identifier, PathEntry, sentence};
use p02_world::WorldDefinition;
use zip::ZipArchive;
use zip::result::{ZipError, ZipResult};

use crate::descriptor::CharacterDefinition;
use crate::discovery::{PackageKind, PackageProblem};
use crate::package::{MAX_PORTRAIT_BYTES, PACKAGE_DESCRIPTOR, PackageFiles, Picture, judge};
use crate::world::{WORLD_DESCRIPTOR, judge_world};

/// How a zip begins: the signature of its first entry.
const ZIP_SIGNATURE: &[u8] = b"PK\x03\x04";

/// The folder beside her descriptor that holds the world she comes with.
const WORLD_FOLDER: &str = "world";

/// A package a person's file holds, judged as a folder of the home is, with
/// each of its files as it was judged: what adding her writes to her
/// folder; and the world it brings, when it brings one.
#[derive(Debug)]
pub struct OfferedPackage {
    pub character: CharacterDefinition,
    /// The world she lives in, when her file brings it: never one of her
    /// package's files.
    pub world: Option<OfferedWorld>,
    /// Her package's files, each by its path in her folder.
    files: BTreeMap<String, Vec<u8>>,
}

/// A world a character file brings: what its package says, and its files
/// as they were judged, its descriptor, its plugins and its passages, which
/// are what adding her writes.
#[derive(Debug)]
pub struct OfferedWorld {
    pub definition: WorldDefinition,
    /// Its package's files, each by its path in the world's folder.
    files: BTreeMap<String, Vec<u8>>,
}

impl OfferedPackage {
    /// The package the file `file` holds. A file that begins as a zip is
    /// her folder zipped: her package is at the archive's root when her
    /// descriptor is there, or else in the one folder at its root that
    /// holds one. Any other file is her descriptor alone. Of a zip only her
    /// package's files and her world's descriptor, plugins and passages are
    /// read, each within its own bound, and nothing is written anywhere.
    ///
    /// # Errors
    ///
    /// [`OfferedPackageError`] naming the first fault of the file.
    pub fn read(file: &[u8]) -> Result<Self, OfferedPackageError> {
        if file.starts_with(ZIP_SIGNATURE) {
            Self::judged(&Zip::open(file).map_err(OfferedPackageError::Zip)?)
        } else {
            Self::judged(&DescriptorAlone(file))
        }
    }

    /// The package `files` hold, judged, with the files read to judge it and
    /// her portrait, read within its bound; and the world they bring.
    fn judged(files: &impl PackageFiles) -> Result<Self, OfferedPackageError> {
        let kept = Kept {
            holder: files,
            files: RefCell::default(),
        };
        let character = judge(&kept)?;

        if let Some(portrait) = character.portrait {
            let bytes = kept
                .read(portrait, MAX_PORTRAIT_BYTES + 1)
                .map_err(|error| OfferedPackageError::UnreadablePortrait(portrait, error))?;

            if bytes.len() > MAX_PORTRAIT_BYTES {
                return Err(OfferedPackageError::PortraitTooLarge(portrait));
            }
        }

        let world = brought(files, character.world.as_ref())?;

        Ok(Self {
            character,
            world,
            files: kept.files.into_inner(),
        })
    }

    /// Her package's files, each by its path in her folder with `/` between
    /// a folder and what it holds.
    pub fn files(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.files
            .iter()
            .map(|(name, bytes)| (name.as_str(), bytes.as_slice()))
    }

    /// Her portrait, when her package has one that is a PNG, a JPEG or a
    /// WebP.
    #[must_use]
    pub fn portrait(&self) -> Option<Picture> {
        Picture::of(self.files.get(self.character.portrait?)?.clone())
    }
}

impl OfferedWorld {
    /// Its package's files, its descriptor, its plugins and its passages,
    /// each by its path in the world's folder with `/` between a folder and
    /// what it holds.
    pub fn files(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.files
            .iter()
            .map(|(name, bytes)| (name.as_str(), bytes.as_slice()))
    }
}

/// The world `files` bring beside her descriptor, in `world/`, judged as a
/// world's package is, with the files read to judge it: none when they
/// bring none, and refused when it is not `hers`, the world her descriptor
/// names.
fn brought(
    files: &impl PackageFiles,
    hers: Option<&Identifier>,
) -> Result<Option<OfferedWorld>, OfferedPackageError> {
    let name = format!("{WORLD_FOLDER}/{WORLD_DESCRIPTOR}");

    if matches!(files.entry(&name), PathEntry::Absent) {
        return Ok(None);
    }

    let kept = Kept {
        holder: files,
        files: RefCell::default(),
    };
    let definition = judge_world(&kept, &name)?;

    if hers != Some(definition.id()) {
        return Err(OfferedPackageError::OtherWorld {
            brought: definition.id().clone(),
        });
    }

    let within = format!("{WORLD_FOLDER}/");
    let files = kept
        .files
        .into_inner()
        .into_iter()
        .filter_map(|(name, bytes)| Some((name.strip_prefix(&within)?.to_owned(), bytes)))
        .collect();

    Ok(Some(OfferedWorld { definition, files }))
}

/// Why a person's file holds no package that can be added: the first fault
/// found in it.
#[derive(Debug, thiserror::Error)]
pub enum OfferedPackageError {
    #[error("character file is a zip that cannot be opened")]
    Zip(#[source] ZipError),
    #[error(transparent)]
    Package(#[from] PackageProblem),
    #[error("character file's {0} could not be read")]
    UnreadablePortrait(&'static str, #[source] io::Error),
    #[error("character file's {0} exceeds the size limit of 2 MiB")]
    PortraitTooLarge(&'static str),
    #[error("character file brings world \"{brought}\", which is not the world she lives in")]
    OtherWorld { brought: Identifier },
}

impl OfferedPackageError {
    /// The fault in plain words, for a person who chose the file rather
    /// than wrote it.
    #[must_use]
    pub fn plainly(&self) -> String {
        match self {
            Self::Zip(_) => "This file is a zip the app cannot open.".to_owned(),
            Self::Package(PackageProblem::Descriptor(error)) => error.plainly().to_owned(),
            Self::Package(PackageProblem::World(error)) => error.plainly().to_owned(),
            Self::Package(PackageProblem::Folder(error)) => error.plainly(),
            Self::Package(PackageProblem::BlankSection(file)) => {
                format!("This file's {file} is empty.")
            }
            Self::Package(PackageProblem::NotAPlugin(file, refusal)) => sentence(&format!(
                "This file's {file} is not a plugin the app can use: {refusal}"
            )),
            Self::Package(PackageProblem::SecondPlugin { file, id }) => {
                format!("This file's {file} is a second plugin with the id \"{id}\".")
            }
            Self::Package(PackageProblem::NotAPassage(file, refusal)) => sentence(&format!(
                "This file's {file} is not a passage the app can use: {refusal}"
            )),
            Self::Package(
                PackageProblem::UnreadableDescriptor(PackageKind::World, _)
                | PackageProblem::DescriptorNotAFile(PackageKind::World),
            ) => format!("This file's {WORLD_FOLDER}/{WORLD_DESCRIPTOR} cannot be read."),
            Self::Package(PackageProblem::UnreadableDescriptor(..)) => {
                format!("This file's {PACKAGE_DESCRIPTOR} cannot be read.")
            }
            // A zip without her descriptor at its root or in its one folder.
            Self::Package(_) => "This file is not a character file this app can read.".to_owned(),
            Self::UnreadablePortrait(file, _) => format!("This file's {file} cannot be read."),
            Self::PortraitTooLarge(file) => {
                format!("This file's {file} is too large to be the character's portrait.")
            }
            Self::OtherWorld { .. } => {
                "The world this file brings is not the one the character lives in.".to_owned()
            }
        }
    }
}

/// A holder's files as they are read from it, each kept as it was read:
/// what is written of a package is what was judged of it.
struct Kept<'a, F> {
    holder: &'a F,
    files: RefCell<BTreeMap<String, Vec<u8>>>,
}

impl<F: PackageFiles> PackageFiles for Kept<'_, F> {
    fn entry(&self, name: &str) -> PathEntry {
        self.holder.entry(name)
    }

    fn list(&self, name: &str) -> io::Result<Vec<(String, PathEntry)>> {
        self.holder.list(name)
    }

    fn read(&self, name: &str, limit: usize) -> io::Result<Vec<u8>> {
        let bytes = self.holder.read(name, limit)?;

        self.files
            .borrow_mut()
            .insert(name.to_owned(), bytes.clone());
        Ok(bytes)
    }
}

/// A package of one file: her descriptor alone, as a file that is not a
/// zip holds it.
struct DescriptorAlone<'a>(&'a [u8]);

impl PackageFiles for DescriptorAlone<'_> {
    fn entry(&self, name: &str) -> PathEntry {
        if name == PACKAGE_DESCRIPTOR {
            PathEntry::File
        } else {
            PathEntry::Absent
        }
    }

    fn list(&self, _: &str) -> io::Result<Vec<(String, PathEntry)>> {
        Err(io::ErrorKind::NotFound.into())
    }

    fn read(&self, name: &str, limit: usize) -> io::Result<Vec<u8>> {
        if name == PACKAGE_DESCRIPTOR {
            Ok(self.0.iter().take(limit).copied().collect())
        } else {
            Err(io::ErrorKind::NotFound.into())
        }
    }
}

/// A package in a zip held in memory, her folder at the archive's root or
/// in one folder of it. A name is read with `\` as `/`, as some Windows
/// tools write it.
struct Zip<'a> {
    archive: RefCell<ZipArchive<Cursor<&'a [u8]>>>,
    /// What her folder holds, each by its path there.
    entries: BTreeMap<String, ZipEntry>,
}

/// An entry of her folder in a zip.
#[derive(Clone, Copy)]
enum ZipEntry {
    /// A file, by its index in the archive.
    File(usize),
    Link,
    Folder,
}

impl<'a> Zip<'a> {
    /// The zip `file` is, with her folder found in it: its entries are
    /// named, and none is read.
    fn open(file: &'a [u8]) -> ZipResult<Self> {
        let archive = ZipArchive::new(Cursor::new(file))?;
        let named: Vec<(String, ZipEntry)> = (0..archive.len())
            .filter_map(|index| {
                let entry = archive.by_index_data(index).ok()?;
                let name = entry.name().ok()?.replace('\\', "/");
                let kind = if name.ends_with('/') {
                    ZipEntry::Folder
                } else if entry.is_symlink() {
                    ZipEntry::Link
                } else {
                    ZipEntry::File(index)
                };

                Some((name, kind))
            })
            .collect();
        let root = folder_of(named.iter().map(|(name, _)| name.as_str()));
        let mut entries = BTreeMap::new();

        for (name, kind) in &named {
            let Some(path) = name.strip_prefix(&root) else {
                continue;
            };
            let path = path.trim_end_matches('/');

            // A zipper may give a folder no entry of its own.
            for (end, _) in path.match_indices('/') {
                entries
                    .entry(path[..end].to_owned())
                    .or_insert(ZipEntry::Folder);
            }

            if !path.is_empty() {
                entries.insert(path.to_owned(), *kind);
            }
        }

        Ok(Self {
            archive: RefCell::new(archive),
            entries,
        })
    }
}

/// Where her folder is in a zip of entries `names`: the archive's root when
/// her descriptor is there, or else the one folder at its root that holds
/// one; when none does, or several do, the root, which holds none.
fn folder_of<'n>(names: impl Iterator<Item = &'n str>) -> String {
    let mut holders = names
        .filter_map(|name| name.strip_suffix(PACKAGE_DESCRIPTOR))
        .filter(|folder| {
            folder.is_empty()
                || folder
                    .strip_suffix('/')
                    .is_some_and(|name| !name.is_empty() && !name.contains('/'))
        })
        .collect::<BTreeSet<_>>()
        .into_iter();

    match (holders.next(), holders.next()) {
        (Some(folder), None) => folder.to_owned(),
        _ => String::new(),
    }
}

impl ZipEntry {
    fn path_entry(self) -> PathEntry {
        match self {
            Self::File(_) => PathEntry::File,
            Self::Link => PathEntry::Link,
            Self::Folder => PathEntry::Directory,
        }
    }
}

impl PackageFiles for Zip<'_> {
    fn entry(&self, name: &str) -> PathEntry {
        self.entries
            .get(name)
            .map_or(PathEntry::Absent, |entry| entry.path_entry())
    }

    fn list(&self, name: &str) -> io::Result<Vec<(String, PathEntry)>> {
        let folder = format!("{name}/");

        Ok(self
            .entries
            .range(folder.clone()..)
            .map_while(|(path, entry)| Some((path.strip_prefix(&folder)?, entry)))
            .filter(|(inside, _)| !inside.contains('/'))
            .map(|(inside, entry)| (inside.to_owned(), entry.path_entry()))
            .collect())
    }

    fn read(&self, name: &str, limit: usize) -> io::Result<Vec<u8>> {
        let Some(ZipEntry::File(index)) = self.entries.get(name) else {
            return Err(io::ErrorKind::NotFound.into());
        };
        let mut bytes = Vec::new();

        // Bounded by the bytes it unpacks to, whatever size the archive
        // claims for it.
        self.archive
            .borrow_mut()
            .by_index(*index)?
            .take(u64::try_from(limit).unwrap_or(u64::MAX))
            .read_to_end(&mut bytes)?;
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use serde_json::json;
    use zip::write::SimpleFileOptions;
    use zip::{CompressionMethod, ZipWriter};

    use super::*;
    use crate::discovery::discover;

    const PICTURE: &[u8] = b"\x89PNG\r\n\x1a\n-png";

    /// Nova's descriptor, whose persona is one section.
    fn descriptor() -> Vec<u8> {
        json!({
            "format": "project02.character.v1",
            "identity": {"id": "nova", "displayName": "Nova"},
            "persona": {"system": ["You are Nova."]},
            "meta": {"version": "1.0.0"},
        })
        .to_string()
        .into_bytes()
    }

    /// A zip of `files` made as a file manager makes one: a name ending in
    /// `/` is a folder's own entry, and each file is deflated.
    fn zipped<'a, S: AsRef<str>>(files: impl IntoIterator<Item = (S, &'a [u8])>) -> Vec<u8> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

        for (name, bytes) in files {
            let name = name.as_ref();

            if name.ends_with('/') {
                zip.add_directory(name, deflated).unwrap();
            } else {
                zip.start_file(name, deflated).unwrap();
                zip.write_all(bytes).unwrap();
            }
        }

        zip.finish().unwrap().into_inner()
    }

    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "a test lays out the folder a zip is judged beside"
    )]
    fn a_zip_is_judged_as_the_same_folder_is_at_its_root_or_inside_its_one_folder() {
        let descriptor = descriptor();
        let package: [(&str, &[u8]); 4] = [
            (PACKAGE_DESCRIPTOR, &descriptor),
            (
                "description/02-the-lighthouse.md",
                b"You keep a lighthouse.\n",
            ),
            (
                "description/01-the-sea.md",
                b"\r\nYou were born by the sea.\r\n",
            ),
            ("portrait.png", PICTURE),
        ];
        let home = tempfile::tempdir().unwrap();

        for (name, bytes) in package {
            let path = format!("characters/nova/{name}")
                .split('/')
                .fold(home.path().to_path_buf(), |path, part| path.join(part));

            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
        }

        let discovery = discover(home.path());
        let in_folder = discovery.find("nova").unwrap();
        let folders: [(String, &[u8]); 2] = [
            ("nova/".to_owned(), b""),
            ("nova/description/".to_owned(), b""),
        ];
        let inside = package.map(|(name, bytes)| (format!("nova/{name}"), bytes));
        let written_on_windows =
            package.map(|(name, bytes)| (format!("nova\\{}", name.replace('/', "\\")), bytes));

        for zip in [
            zipped(package),
            zipped(folders.into_iter().chain(inside)),
            zipped(written_on_windows),
        ] {
            let offered = OfferedPackage::read(&zip).unwrap();

            assert_eq!(&offered.character, in_folder);
            assert_eq!(
                offered.files().collect::<BTreeMap<_, _>>(),
                BTreeMap::from(package)
            );
            assert_eq!(
                offered.portrait(),
                Some(Picture {
                    media_type: "image/png",
                    bytes: PICTURE.to_vec(),
                })
            );
        }
    }

    #[test]
    fn what_is_beside_her_packages_files_in_a_zip_is_passed_over() {
        let descriptor = descriptor();
        let files: [(&str, &[u8]); 8] = [
            ("nova/project02.character.json", &descriptor),
            (
                "nova/description/01-the-sea.md",
                b"You were born by the sea.",
            ),
            ("nova/description/.DS_Store", b"\0\x01"),
            ("nova/.DS_Store", b"\0\x01"),
            ("nova/notes.txt", b"Mine."),
            ("nova/portrait.gif", b"GIF89a"),
            (
                "__MACOSX/nova/._project02.character.json",
                b"\0\x05\x16\x07",
            ),
            ("read-me.txt", b"Unzip me."),
        ];
        let offered = OfferedPackage::read(&zipped(files)).unwrap();

        assert_eq!(
            offered.files().map(|(name, _)| name).collect::<Vec<_>>(),
            ["description/01-the-sea.md", PACKAGE_DESCRIPTOR]
        );
        assert_eq!(
            offered.character.persona.sections(),
            ["You are Nova.", "You were born by the sea."]
        );
        assert_eq!(offered.portrait(), None);
    }

    #[test]
    fn a_world_beside_her_descriptor_comes_with_its_plugins_as_they_were_read() {
        let mut descriptor: serde_json::Value = serde_json::from_slice(&descriptor()).unwrap();

        descriptor["world"] = json!("lagoon");

        let descriptor = descriptor.to_string();
        let world = json!({
            "format": "project02.world.v1",
            "id": "lagoon",
            "name": "The Lagoon",
            "places": [{"id": "quay", "name": "The Quay"}],
        })
        .to_string();
        let barge = format!(
            "export const manifest = {};\nexport function tells() {{ return ['The barge is in.']; \
             }}\n",
            json!({
                "format": "project02.world-plugin.v1",
                "id": "barge",
                "name": "The Barge",
                "summary": "Supplies at the quay every week",
                "version": "1.0.0",
                "icon": "box",
                "tint": "brown",
            })
        );
        let offered = OfferedPackage::read(&zipped([
            ("nova/project02.character.json", descriptor.as_bytes()),
            ("nova/world/project02.world.json", world.as_bytes()),
            ("nova/world/plugins/barge.js", barge.as_bytes()),
            ("nova/world/plugins/.DS_Store", b"\0\x01".as_slice()),
        ]))
        .unwrap();
        let brought = offered.world.as_ref().unwrap();

        assert_eq!(
            brought
                .definition
                .plugins()
                .iter()
                .map(|plugin| plugin.name())
                .collect::<Vec<_>>(),
            ["The Barge"]
        );
        assert_eq!(
            brought.files().collect::<BTreeMap<_, _>>(),
            BTreeMap::from([
                ("plugins/barge.js", barge.as_bytes()),
                (WORLD_DESCRIPTOR, world.as_bytes()),
            ])
        );
        assert_eq!(
            offered.files().map(|(name, _)| name).collect::<Vec<_>>(),
            [PACKAGE_DESCRIPTOR]
        );
    }

    #[test]
    fn a_world_beside_her_descriptor_that_does_not_read_refuses_the_file() {
        let descriptor = descriptor();
        let refusal = OfferedPackage::read(&zipped([
            ("nova/project02.character.json", descriptor.as_slice()),
            ("nova/world/project02.world.json", b"{not json".as_slice()),
        ]))
        .unwrap_err();

        assert_eq!(
            refusal.plainly(),
            "This file gives the character's world in a way the app cannot read."
        );
    }

    #[test]
    fn an_entry_that_unpacks_past_its_bound_refuses_the_file() {
        let descriptor = descriptor();
        let mut portrait = PICTURE.to_vec();

        portrait.resize(2 * 1024 * 1024 + 1, 0);

        let section = vec![b'a'; 64 * 1024 + 1];
        let refused = |file: (&str, &[u8])| {
            OfferedPackage::read(&zipped([(PACKAGE_DESCRIPTOR, descriptor.as_slice()), file]))
                .unwrap_err()
                .plainly()
        };

        assert_eq!(
            refused(("portrait.png", &portrait)),
            "This file's portrait.png is too large to be the character's portrait."
        );
        assert_eq!(
            refused(("description/01-the-sea.md", &section)),
            "This file's description/01-the-sea.md is too large to be part of the character's \
             description."
        );
    }

    #[test]
    fn a_zip_without_her_descriptor_at_its_root_or_in_its_one_folder_is_not_a_character_file() {
        let descriptor = descriptor();

        for files in [
            vec![(
                "nova/description/01-the-sea.md",
                b"You were born by the sea.".as_slice(),
            )],
            vec![
                ("nova/project02.character.json", descriptor.as_slice()),
                ("lyra/project02.character.json", descriptor.as_slice()),
            ],
            vec![(
                "characters/nova/project02.character.json",
                descriptor.as_slice(),
            )],
        ] {
            assert_eq!(
                OfferedPackage::read(&zipped(files)).unwrap_err().plainly(),
                "This file is not a character file this app can read."
            );
        }

        let whole = zipped([(PACKAGE_DESCRIPTOR, descriptor.as_slice())]);

        assert_eq!(
            OfferedPackage::read(&whole[..whole.len() / 2])
                .unwrap_err()
                .plainly(),
            "This file is a zip the app cannot open."
        );
    }
}
