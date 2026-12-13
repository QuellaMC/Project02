use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io;
use std::marker::PhantomData;
use std::path::{Path, PathBuf};

use p02_shared::{Identifier, PathEntry, describe_entry, list_directory, read_at_most};
use p02_world::{PassageError, WorldDefinition};
use rust_embed::RustEmbed;

use crate::descriptor::{CharacterDefinition, ParseDescriptorError};
use crate::folder::FolderError;
use crate::package::{PACKAGE_DESCRIPTOR, PackageFiles, Picture, judge, picture};
use crate::world::{ParseWorldError, WORLD_DESCRIPTOR, judge_world};

/// The character packages compiled into the daemon: the whole of
/// `packages/`, each in the folder it was authored in.
#[derive(RustEmbed)]
#[folder = "packages/"]
pub(crate) struct Bundled;

/// The world packages compiled into the daemon: the whole of `worlds/`,
/// each in the folder it was authored in.
#[derive(RustEmbed)]
#[folder = "worlds/"]
pub(crate) struct BundledWorlds;

/// Where a home keeps the character packages its person added, a folder
/// each.
pub const HOME_PACKAGES: &str = "characters";

/// Where a home keeps the world packages its person added, or a character
/// file brought, a folder each.
pub const HOME_WORLDS: &str = "worlds";

/// What discovery found: the characters it published, in id order, and a
/// diagnostic for each package it could not publish.
#[derive(Debug)]
pub struct Discovery {
    pub characters: Vec<CharacterDefinition>,
    pub diagnostics: Vec<PackageDiagnostic>,
}

/// What discovery found of worlds: the world packages it published, in id
/// order, and a diagnostic for each it could not publish.
#[derive(Debug)]
pub struct WorldPackages {
    pub worlds: Vec<WorldDefinition>,
    pub diagnostics: Vec<PackageDiagnostic>,
}

/// A package discovery could not publish, and why.
#[derive(Debug)]
pub struct PackageDiagnostic {
    pub location: PackageLocation,
    /// The folder the package was found in, which names what it was meant
    /// to be; none for a home's folder of packages that cannot be listed.
    pub folder: Option<String>,
    pub problem: PackageProblem,
}

/// Which kind of package a problem is of.
#[derive(Clone, Copy, Debug)]
pub enum PackageKind {
    Character,
    World,
}

/// Where a problem lies: in a package compiled into the daemon, or at a
/// path in the home.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PackageLocation {
    Bundled,
    Home(PathBuf),
}

/// Why a package was not published.
#[derive(Debug, thiserror::Error)]
pub enum PackageProblem {
    #[error("{0} package source is unavailable")]
    SourceUnavailable(PackageKind, #[source] io::Error),
    #[error("{0} package directories must be real directories")]
    LinkedDirectory(PackageKind),
    #[error("{0} package directory could not be read")]
    UnreadableDirectory(PackageKind, #[source] io::Error),
    #[error("{0} package descriptor must be a regular file")]
    DescriptorNotAFile(PackageKind),
    #[error("{0} package descriptor is unreadable")]
    UnreadableDescriptor(PackageKind, #[source] io::Error),
    #[error(transparent)]
    Descriptor(#[from] ParseDescriptorError),
    #[error(transparent)]
    World(#[from] ParseWorldError),
    /// One of its folders of text files, or a file in one, that breaks
    /// that folder's rule: her description's, a world's plugins' or its
    /// lore's.
    #[error(transparent)]
    Folder(#[from] FolderError),
    #[error("character package {0} must not be blank")]
    BlankSection(String),
    /// A file that makes no plugin, in the words of the first rule it
    /// breaks.
    #[error("world package {0} is not a plugin: {1}")]
    NotAPlugin(String, String),
    #[error("world package {file} is a second plugin \"{id}\"")]
    SecondPlugin { file: String, id: Identifier },
    #[error("world package {0} is not a passage: {1}")]
    NotAPassage(String, PassageError),
    #[error("{kind} package folder must match its {member} \"{claimed}\"", member = .kind.id_member())]
    IdMismatch {
        kind: PackageKind,
        claimed: Identifier,
    },
    /// Another package of its kind already has its id, or one differing
    /// from it only by case: the two would share one folder of data.
    #[error(
        "another {kind} package, \"{taken}\", already has this id or one differing from it only \
         by case; rename or remove this package"
    )]
    DuplicateId {
        kind: PackageKind,
        taken: Identifier,
    },
}

impl PackageKind {
    /// The member of its descriptor that gives its id.
    fn id_member(self) -> &'static str {
        match self {
            Self::Character => "identity.id",
            Self::World => "id",
        }
    }
}

impl fmt::Display for PackageKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Character => "character",
            Self::World => "world",
        })
    }
}

/// Where a character offered to a home would stand once her package is
/// written in her folder there, against the packages published now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// No package of the home is her.
    New,
    /// Her package is published in this very version.
    Same,
    /// Her package is published in another version.
    OtherVersion,
    /// She comes with the app, so no package of the home can be her.
    BuiltIn,
}

/// Why a character offered to a home would not be published from her
/// folder there: a folder of its packages is named by an id differing from
/// hers only by case, and the two would share one data directory, and on a
/// disk that ignores case one folder.
#[derive(Debug, thiserror::Error)]
#[error(
    "another character here, \"{taken}\", differs from \"{id}\" only in capital letters, and the \
     two cannot both be added"
)]
pub struct IdTaken {
    pub id: Identifier,
    pub taken: Identifier,
}

/// Why no published character answers to an id.
#[derive(Debug, thiserror::Error)]
pub enum FindCharacterError<'a> {
    /// No package was meant to be her.
    #[error("character \"{id}\" was not found; the characters are {}", listed(.published))]
    NotFound {
        id: String,
        /// Every character published, in id order.
        published: Vec<&'a Identifier>,
    },
    /// A package meant to be her was not published, or the folder that
    /// might hold her could not be read.
    #[error("character \"{id}\" cannot be used: {}", described(.problems))]
    Unpublished {
        id: String,
        problems: Vec<&'a PackageDiagnostic>,
    },
}

fn listed(ids: &[&Identifier]) -> String {
    if ids.is_empty() {
        return "none".to_owned();
    }

    ids.iter()
        .map(|id| id.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

fn described(problems: &[&PackageDiagnostic]) -> String {
    problems
        .iter()
        .map(|diagnostic| {
            let location = match &diagnostic.location {
                PackageLocation::Bundled => "the bundled packages".to_owned(),
                PackageLocation::Home(path) => path.display().to_string(),
            };

            format!("{} (at {location})", diagnostic.problem)
        })
        .collect::<Vec<_>>()
        .join("; ")
}

impl Discovery {
    /// The character published as `id`, or why there is none.
    ///
    /// # Errors
    ///
    /// [`FindCharacterError`] saying why there is no such character.
    pub fn find(&self, id: &str) -> Result<&CharacterDefinition, FindCharacterError<'_>> {
        if let Some(character) = self
            .characters
            .iter()
            .find(|character| character.profile.id.as_str() == id)
        {
            return Ok(character);
        }

        let problems: Vec<&PackageDiagnostic> = self
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.concerns(id))
            .collect();

        Err(if problems.is_empty() {
            FindCharacterError::NotFound {
                id: id.to_owned(),
                published: self
                    .characters
                    .iter()
                    .map(|character| &character.profile.id)
                    .collect(),
            }
        } else {
            FindCharacterError::Unpublished {
                id: id.to_owned(),
                problems,
            }
        })
    }

    /// Where `character` would stand once her package is written in her
    /// folder of the home this discovery read, judged by the rule it
    /// publishes by, the bundled packages first and no id twice even by
    /// case: built in when she comes with the app; refused when a folder of
    /// the home's packages, published or not, has her id in other capital
    /// letters, since one of the two would be left unpublished; installed
    /// when a package of her very id is published; new otherwise.
    ///
    /// # Errors
    ///
    /// [`IdTaken`] naming the folder whose id differs from hers only by
    /// case.
    pub fn standing(&self, character: &CharacterDefinition) -> Result<Standing, IdTaken> {
        let id = &character.profile.id;

        if is_bundled(id) {
            return Ok(Standing::BuiltIn);
        }

        let taken = self
            .characters
            .iter()
            .map(|published| published.profile.id.clone())
            .chain(
                self.diagnostics
                    .iter()
                    .filter_map(|diagnostic| Identifier::new(diagnostic.folder.as_deref()?).ok()),
            )
            .find(|folder| folder.collision_key() == id.collision_key() && folder != id);

        if let Some(taken) = taken {
            return Err(IdTaken {
                id: id.clone(),
                taken,
            });
        }

        Ok(
            match self
                .characters
                .iter()
                .find(|published| published.profile.id == *id)
            {
                None => Standing::New,
                Some(published) if published.version == character.version => Standing::Same,
                Some(_) => Standing::OtherVersion,
            },
        )
    }
}

/// Whether `id` is a character that comes with the app, or differs from
/// one only by case: no package of a home can be her, since the bundled
/// packages are published first.
#[must_use]
pub fn is_bundled(id: &Identifier) -> bool {
    compiled_in::<Bundled>(id)
}

/// Whether `id` is a world that comes with the app, or differs from one
/// only by case: no package of a home can be it, since the bundled packages
/// are published first.
#[must_use]
pub fn is_bundled_world(id: &Identifier) -> bool {
    compiled_in::<BundledWorlds>(id)
}

/// Her portrait, read now from the package of hers discovery published,
/// which is the compiled-in one when she comes with the app: none when it
/// has none, or none a portrait may be.
#[must_use]
pub fn portrait(home: &Path, character: &CharacterDefinition) -> Option<Picture> {
    let name = character.portrait?;
    let id = character.profile.id.as_str();

    if is_bundled(&character.profile.id) {
        picture(&Compiled::<Bundled>::new(id), name)
    } else {
        picture(&Folder(&home.join(HOME_PACKAGES).join(id)), name)
    }
}

impl WorldPackages {
    /// The world published as `id`.
    #[must_use]
    pub fn find(&self, id: &Identifier) -> Option<&WorldDefinition> {
        self.worlds.iter().find(|world| world.id() == id)
    }
}

impl PackageDiagnostic {
    /// Whether the diagnostic may say why character `id` is missing: her
    /// folder's, a package claiming her id from another folder, or a home
    /// packages folder that could not be listed.
    fn concerns(&self, id: &str) -> bool {
        self.folder.is_none()
            || self.folder.as_deref() == Some(id)
            || matches!(&self.problem, PackageProblem::IdMismatch { claimed, .. } if claimed.as_str() == id)
    }
}

/// The character packages of `home`: those compiled into the daemon, and
/// those the person put in folders under `<home>/characters/`, found by
/// the rule [`found`] finds every package by.
#[must_use]
pub fn discover(home: &Path) -> Discovery {
    let (characters, diagnostics) = found(home);

    Discovery {
        characters,
        diagnostics,
    }
}

/// The world packages of `home`: those compiled into the daemon, and those
/// in folders under `<home>/worlds/`, found by the rule [`found`] finds
/// every package by.
#[must_use]
pub fn discover_worlds(home: &Path) -> WorldPackages {
    let (worlds, diagnostics) = found(home);

    WorldPackages {
        worlds,
        diagnostics,
    }
}

/// What a package is of, for the one walk that finds both kinds: where
/// the home keeps them and which are compiled in, the file that says what
/// one is, and how its files are judged.
pub(crate) trait Packaged: Sized {
    const KIND: PackageKind;
    /// The home's folder of them.
    const FOLDER: &'static str;
    /// The file of a package that says what it is.
    const DESCRIPTOR: &'static str;
    /// Those compiled into the daemon.
    type Compiled: RustEmbed;

    /// What a package's files make, or the first rule they break.
    fn judged(files: &impl PackageFiles) -> Result<Self, PackageProblem>;

    /// Its id, which names its folder.
    fn id(&self) -> &Identifier;
}

impl Packaged for CharacterDefinition {
    const KIND: PackageKind = PackageKind::Character;
    const FOLDER: &'static str = HOME_PACKAGES;
    const DESCRIPTOR: &'static str = PACKAGE_DESCRIPTOR;
    type Compiled = Bundled;

    fn judged(files: &impl PackageFiles) -> Result<Self, PackageProblem> {
        judge(files)
    }

    fn id(&self) -> &Identifier {
        &self.profile.id
    }
}

impl Packaged for WorldDefinition {
    const KIND: PackageKind = PackageKind::World;
    const FOLDER: &'static str = HOME_WORLDS;
    const DESCRIPTOR: &'static str = WORLD_DESCRIPTOR;
    type Compiled = BundledWorlds;

    fn judged(files: &impl PackageFiles) -> Result<Self, PackageProblem> {
        judge_world(files, WORLD_DESCRIPTOR)
    }

    fn id(&self) -> &Identifier {
        WorldDefinition::id(self)
    }
}

/// The packages of kind `P` that `home` has, in id order, and a diagnostic
/// for each it could not publish. A package is published when its files
/// read, its folder is named by its id, and no package before it, the
/// compiled-in ones first and then the home's in name order, has its id or
/// one differing from it only by case.
fn found<P: Packaged>(home: &Path) -> (Vec<P>, Vec<PackageDiagnostic>) {
    let mut diagnostics = Vec::new();
    let mut candidates = Vec::new();
    let found = bundled_folders::<P::Compiled>()
        .into_iter()
        .map(|folder| {
            candidate::<P>(&Compiled::<P::Compiled>::new(&folder), &folder, |_| {
                PackageLocation::Bundled
            })
        })
        .chain(home_packages::<P>(home));

    for package in found {
        match package {
            Ok(candidate) => candidates.push(candidate),
            Err(diagnostic) => diagnostics.push(diagnostic),
        }
    }

    let published = publish(candidates, &mut diagnostics);

    diagnostics.sort_by(|left, right| {
        (&left.location, &left.folder).cmp(&(&right.location, &right.folder))
    });

    (published, diagnostics)
}

/// A package that read whole, from the folder its id names.
struct Candidate<P> {
    location: PackageLocation,
    package: P,
}

/// The entries of the home's folder of packages of kind `P` that could be
/// packages, in name order: each folder is read, a link or an entry that
/// cannot be told apart is refused, and anything else is ignored. The
/// folder may itself be a link. When nothing is there the home has no
/// packages of its own, and anything there that does not list, a link
/// leading nowhere among them, leaves the source unavailable.
fn home_packages<P: Packaged>(home: &Path) -> Vec<Result<Candidate<P>, PackageDiagnostic>> {
    let root = home.join(P::FOLDER);

    if matches!(describe_entry(&root), PathEntry::Absent) {
        return Vec::new();
    }

    let mut entries = match list_directory(&root) {
        Ok(entries) => entries,
        Err(error) => {
            return vec![Err(PackageDiagnostic {
                location: PackageLocation::Home(root),
                folder: None,
                problem: PackageProblem::SourceUnavailable(P::KIND, error),
            })];
        }
    };

    entries.sort_by(|(left, _), (right, _)| left.cmp(right));
    entries
        .into_iter()
        .filter_map(|(name, entry)| {
            let directory = root.join(&name);
            let folder = name.to_string_lossy().into_owned();
            let problem = match entry {
                PathEntry::Directory => {
                    return Some(candidate(&Folder(&directory), &folder, |file| {
                        PackageLocation::Home(within(&directory, file))
                    }));
                }
                PathEntry::Link => PackageProblem::LinkedDirectory(P::KIND),
                PathEntry::Unreadable(error) => PackageProblem::UnreadableDirectory(P::KIND, error),
                PathEntry::File | PathEntry::Other | PathEntry::Absent => return None,
            };

            Some(Err(PackageDiagnostic {
                location: PackageLocation::Home(directory),
                folder: Some(folder),
                problem,
            }))
        })
        .collect()
}

/// The package `files` hold, from the folder `folder`, which must be named
/// by its id; or why it is not published, at the entry at fault, which
/// `located` places: one of its folders of text files or a file in one, or
/// else its descriptor.
fn candidate<P: Packaged>(
    files: &impl PackageFiles,
    folder: &str,
    located: impl Fn(&str) -> PackageLocation,
) -> Result<Candidate<P>, PackageDiagnostic> {
    let problem = match P::judged(files) {
        Ok(package) if package.id().as_str() == folder => {
            return Ok(Candidate {
                location: located(P::DESCRIPTOR),
                package,
            });
        }
        Ok(package) => PackageProblem::IdMismatch {
            kind: P::KIND,
            claimed: package.id().clone(),
        },
        Err(problem) => problem,
    };
    let location = located(match &problem {
        PackageProblem::Folder(error) => error.entry(),
        PackageProblem::BlankSection(file)
        | PackageProblem::NotAPlugin(file, _)
        | PackageProblem::SecondPlugin { file, .. }
        | PackageProblem::NotAPassage(file, _) => file,
        _ => P::DESCRIPTOR,
    });

    Err(PackageDiagnostic {
        location,
        folder: Some(folder.to_owned()),
        problem,
    })
}

/// Whether `id` is the folder of a package `E` compiled in, or differs
/// from one only by case.
fn compiled_in<E: RustEmbed>(id: &Identifier) -> bool {
    bundled_folders::<E>().iter().any(|folder| {
        Identifier::new(folder).is_ok_and(|bundled| bundled.collision_key() == id.collision_key())
    })
}

/// The folders of the packages `E` compiles into the daemon, in name
/// order.
fn bundled_folders<E: RustEmbed>() -> BTreeSet<String> {
    E::iter()
        .filter_map(|file| Some(file.split_once('/')?.0.to_owned()))
        .collect()
}

/// A package compiled into the daemon among those `E` holds, by the folder
/// it was authored in.
struct Compiled<'a, E> {
    folder: &'a str,
    embedded: PhantomData<E>,
}

impl<'a, E: RustEmbed> Compiled<'a, E> {
    fn new(folder: &'a str) -> Self {
        Self {
            folder,
            embedded: PhantomData,
        }
    }

    fn path(&self, name: &str) -> String {
        format!("{}/{name}", self.folder)
    }
}

impl<E: RustEmbed> PackageFiles for Compiled<'_, E> {
    fn entry(&self, name: &str) -> PathEntry {
        let path = self.path(name);
        let folder = format!("{path}/");

        if E::get(&path).is_some() {
            PathEntry::File
        } else if E::iter().any(|file| file.starts_with(&folder)) {
            PathEntry::Directory
        } else {
            PathEntry::Absent
        }
    }

    fn list(&self, name: &str) -> io::Result<Vec<(String, PathEntry)>> {
        let folder = format!("{}/", self.path(name));
        let mut entries = BTreeMap::new();

        for file in E::iter() {
            if let Some(inside) = file.strip_prefix(&folder) {
                let (name, entry) = match inside.split_once('/') {
                    Some((folder, _)) => (folder, PathEntry::Directory),
                    None => (inside, PathEntry::File),
                };

                entries.insert(name.to_owned(), entry);
            }
        }

        Ok(entries.into_iter().collect())
    }

    fn read(&self, name: &str, limit: usize) -> io::Result<Vec<u8>> {
        let file = E::get(&self.path(name)).ok_or(io::ErrorKind::NotFound)?;

        Ok(file.data.iter().take(limit).copied().collect())
    }
}

/// A package in a folder of the home, read through the fs seam.
struct Folder<'a>(&'a Path);

impl PackageFiles for Folder<'_> {
    fn entry(&self, name: &str) -> PathEntry {
        describe_entry(&within(self.0, name))
    }

    fn list(&self, name: &str) -> io::Result<Vec<(String, PathEntry)>> {
        Ok(list_directory(&within(self.0, name))?
            .into_iter()
            .map(|(name, entry)| (name.to_string_lossy().into_owned(), entry))
            .collect())
    }

    fn read(&self, name: &str, limit: usize) -> io::Result<Vec<u8>> {
        read_at_most(&within(self.0, name), limit)
    }
}

/// Where `name`, a path in a package's folder with `/` between a folder
/// and what it holds, is in `directory`.
fn within(directory: &Path, name: &str) -> PathBuf {
    name.split('/')
        .fold(directory.to_path_buf(), |path, part| path.join(part))
}

/// The first candidate of each id, ids differing only by case being one,
/// in id order; each later one is diagnosed.
fn publish<P: Packaged>(
    candidates: Vec<Candidate<P>>,
    diagnostics: &mut Vec<PackageDiagnostic>,
) -> Vec<P> {
    let mut published: BTreeMap<String, P> = BTreeMap::new();

    for Candidate { location, package } in candidates {
        let key = package.id().collision_key();

        match published.get(&key) {
            Some(taken) => diagnostics.push(PackageDiagnostic {
                location,
                folder: Some(package.id().to_string()),
                problem: PackageProblem::DuplicateId {
                    kind: P::KIND,
                    taken: taken.id().clone(),
                },
            }),
            None => {
                published.insert(key, package);
            }
        }
    }

    published.into_values().collect()
}

#[cfg(test)]
mod tests {
    use p02_shared::{DanglingLinks, canonical_path};
    use p02_world::MAX_PLUGIN_BYTES;
    use serde_json::json;
    use tempfile::TempDir;

    use super::*;
    use crate::descriptor::MAX_DESCRIPTOR_BYTES;

    /// A home spelled canonically: macOS reaches its temporary directory
    /// through a link, and Windows through short names.
    struct Home {
        _directory: TempDir,
        root: PathBuf,
    }

    impl Home {
        fn new() -> Self {
            let directory = tempfile::tempdir().unwrap();
            let root = canonical_path(directory.path(), DanglingLinks::Keep).unwrap();

            Self {
                _directory: directory,
                root,
            }
        }

        fn path(&self, relative: &str) -> PathBuf {
            relative
                .split('/')
                .fold(self.root.clone(), |path, name| path.join(name))
        }

        #[expect(
            clippy::disallowed_methods,
            reason = "a test lays out the home discovery reads"
        )]
        fn write(&self, relative: &str, content: &[u8]) -> &Self {
            let path = self.path(relative);

            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, content).unwrap();
            self
        }

        #[expect(
            clippy::disallowed_methods,
            reason = "a test lays out the home discovery reads"
        )]
        fn folder(&self, relative: &str) -> &Self {
            std::fs::create_dir_all(self.path(relative)).unwrap();
            self
        }

        #[expect(
            clippy::disallowed_methods,
            reason = "a test lays out the home discovery reads"
        )]
        fn link(&self, relative: &str, target: &Path) -> &Self {
            #[cfg(unix)]
            std::os::unix::fs::symlink(target, self.path(relative)).unwrap();
            #[cfg(windows)]
            {
                let link = self.path(relative);
                let made = if matches!(describe_entry(target), PathEntry::Directory) {
                    std::os::windows::fs::symlink_dir(target, link)
                } else {
                    std::os::windows::fs::symlink_file(target, link)
                };

                made.unwrap();
            }
            self
        }

        fn package(&self, folder: &str, id: &str, display_name: &str) -> &Self {
            let descriptor = json!({
                "format": "project02.character.v1",
                "identity": {"id": id, "displayName": display_name},
                "persona": {"system": [format!("You are {display_name}.")]},
                "meta": {"version": "1.0.0"},
            });

            self.write(
                &format!("characters/{folder}/{PACKAGE_DESCRIPTOR}"),
                descriptor.to_string().as_bytes(),
            )
        }

        fn descriptor(&self, folder: &str) -> PackageLocation {
            PackageLocation::Home(self.path(&format!("characters/{folder}/{PACKAGE_DESCRIPTOR}")))
        }
    }

    fn ids(discovery: &Discovery) -> Vec<&str> {
        discovery
            .characters
            .iter()
            .map(|character| character.profile.id.as_str())
            .collect()
    }

    fn reported(discovery: &Discovery) -> Vec<(PackageLocation, Option<&str>)> {
        discovery
            .diagnostics
            .iter()
            .map(|diagnostic| (diagnostic.location.clone(), diagnostic.folder.as_deref()))
            .collect()
    }

    fn said(discovery: &Discovery) -> Vec<String> {
        discovery
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.problem.to_string())
            .collect()
    }

    /// A descriptor of hers that gives no persona.
    fn without_persona(id: &str) -> Vec<u8> {
        json!({
            "format": "project02.character.v1",
            "identity": {"id": id, "displayName": id},
            "meta": {"version": "1.0.0"},
        })
        .to_string()
        .into_bytes()
    }

    #[test]
    fn packages_in_the_home_are_listed_beside_the_bundled_ones_in_id_order() {
        let home = Home::new();

        home.package("zeta", "zeta", "Zeta")
            .package("alpha", "alpha", "Alpha")
            .write("characters/notes.txt", b"Not a package.");

        let discovery = discover(&home.root);
        let worlds = discover_worlds(&home.root);

        assert_eq!(ids(&discovery), ["alpha", "mira", "wren", "zeta"]);
        assert!(discovery.diagnostics.is_empty());
        assert_eq!(
            worlds
                .worlds
                .iter()
                .map(|world| world.id().as_str())
                .collect::<Vec<_>>(),
            ["sevenlock", "the-port"]
        );
        assert!(worlds.diagnostics.is_empty());
    }

    #[test]
    fn a_broken_package_is_diagnosed_with_its_folder_and_where_it_lies() {
        let home = Home::new();

        home.write(
            "characters/malformed/project02.character.json",
            b"{not json",
        )
        .package("nameless", "nameless", " ")
        .package("misfiled", "elsewhere", "Elsewhere")
        .folder("characters/empty")
        .folder("characters/nested/project02.character.json")
        .write(
            "characters/huge/project02.character.json",
            &vec![b' '; MAX_DESCRIPTOR_BYTES + 1],
        );

        let discovery = discover(&home.root);

        assert_eq!(ids(&discovery), ["mira", "wren"]);
        assert_eq!(
            reported(&discovery),
            [
                "empty",
                "huge",
                "malformed",
                "misfiled",
                "nameless",
                "nested"
            ]
            .map(|folder| (home.descriptor(folder), Some(folder)))
        );

        let said = said(&discovery);

        assert_eq!(
            said[0],
            "character package descriptor must be a regular file"
        );
        assert!(said[1].contains("size limit"), "{}", said[1]);
        assert!(said[2].contains("valid JSON"), "{}", said[2]);
        assert!(said[3].contains("\"elsewhere\""), "{}", said[3]);
        assert!(said[4].contains("identity.displayName"), "{}", said[4]);
    }

    #[test]
    fn her_description_is_her_personas_sections_then_her_files_in_the_order_of_their_names() {
        let home = Home::new();

        home.package("nova", "nova", "Nova")
            .write("characters/nova/description/b-later.md", b"  Later.\n\n")
            .write("characters/nova/description/B-upper.md", b"Upper.")
            .write(
                "characters/nova/description/01-first.md",
                b"\r\nFirst,\nthen more.\r\n",
            )
            .write("characters/nova/description/.DS_Store", b"\0\x01")
            .write(
                "characters/lyra/project02.character.json",
                &without_persona("lyra"),
            )
            .write("characters/lyra/description/01.md", b"You are Lyra.\n");

        let discovery = discover(&home.root);
        let sections = |id| discovery.find(id).unwrap().persona.sections();

        assert!(discovery.diagnostics.is_empty(), "{:?}", said(&discovery));
        assert_eq!(
            sections("nova"),
            ["You are Nova.", "First,\nthen more.", "Upper.", "Later."]
        );
        assert_eq!(sections("lyra"), ["You are Lyra."]);
    }

    #[test]
    fn her_description_is_refused_by_the_first_rule_it_breaks_naming_the_file_where_it_lies() {
        let home = Home::new();
        let longest = format!("{}.md", "a".repeat(61));
        let too_long = format!("description/b{longest}");
        let described = |folder: &str, files: usize| {
            home.package(folder, folder, folder);

            for index in 0..files {
                home.write(
                    &format!("characters/{folder}/description/{index:02}.md"),
                    b"A section.",
                );
            }
        };

        described("full", 31);
        home.write(
            &format!("characters/full/description/{longest}"),
            &vec![b'a'; 64 * 1024],
        );
        described("crowded", 33);
        home.package("long", "long", "Long")
            .write(&format!("characters/long/{too_long}"), b"Long.")
            .package("heavy", "heavy", "Heavy")
            .write(
                "characters/heavy/description/01.md",
                &vec![b'a'; 64 * 1024 + 1],
            )
            .package("notes", "notes", "Notes")
            .write("characters/notes/description/notes.txt", b"Notes.")
            .package("nested", "nested", "Nested")
            .write("characters/nested/description/old/01.md", b"Old.")
            .package("binary", "binary", "Binary")
            .write("characters/binary/description/01.md", b"\xff\xfe")
            .package("blank", "blank", "Blank")
            .write("characters/blank/description/01.md", b" \r\n\t ")
            .package("flat", "flat", "Flat")
            .write("characters/flat/description", b"Not a folder.")
            .write(
                "characters/silent/project02.character.json",
                &without_persona("silent"),
            );

        let discovery = discover(&home.root);

        assert_eq!(ids(&discovery), ["full", "mira", "wren"]);
        assert_eq!(discovery.find("full").unwrap().persona.sections().len(), 33);
        assert_eq!(
            reported(&discovery),
            [
                ("binary", "description/01.md"),
                ("blank", "description/01.md"),
                ("crowded", "description"),
                ("flat", "description"),
                ("heavy", "description/01.md"),
                ("long", too_long.as_str()),
                ("nested", "description/old"),
                ("notes", "description/notes.txt"),
                ("silent", PACKAGE_DESCRIPTOR),
            ]
            .map(|(folder, file)| {
                (
                    PackageLocation::Home(home.path(&format!("characters/{folder}/{file}"))),
                    Some(folder),
                )
            })
        );

        for (said, fragment) in said(&discovery).iter().zip([
            "description/01.md must be UTF-8 text",
            "description/01.md must not be blank",
            "description must hold 32 description files at most",
            "description must be a folder",
            "description/01.md exceeds the size limit of 64 KiB",
            "must be a file named with 1 to 64 ASCII letters",
            "description/old must be a file named",
            "description/notes.txt must be a file named",
            "must give her description, in persona.system or in description/",
        ]) {
            assert!(said.contains(fragment), "{said} lacks {fragment}");
        }

        let PackageProblem::Folder(notes) = &discovery.diagnostics[7].problem else {
            panic!("{:?}", discovery.diagnostics[7]);
        };

        assert_eq!(
            notes.plainly(),
            "This file's description/notes.txt is not a description file the app can read."
        );
    }

    #[test]
    fn her_portrait_is_the_first_of_its_names_her_folder_holds_and_a_picture_by_its_first_bytes() {
        let home = Home::new();
        let png = b"\x89PNG\r\n\x1a\n-png".to_vec();
        let jpeg = b"\xff\xd8\xff\xe0-jpeg";
        let webp = b"RIFF\x10\0\0\0WEBPVP8 -webp";
        let mut largest = png.clone();

        largest.resize(2 * 1024 * 1024, 0);

        let mut too_large = largest.clone();

        too_large.push(0);
        home.package("named", "named", "Named")
            .write("characters/named/portrait.jpg", &png)
            .write("characters/named/portrait.webp", webp)
            .package("jpeg", "jpeg", "Jpeg")
            .write("characters/jpeg/portrait.jpeg", jpeg)
            .package("webp", "webp", "Webp")
            .write("characters/webp/portrait.webp", webp)
            .package("largest", "largest", "Largest")
            .write("characters/largest/portrait.png", &largest)
            .package("too-large", "too-large", "Too Large")
            .write("characters/too-large/portrait.png", &too_large)
            .package("text", "text", "Text")
            .write("characters/text/portrait.png", b"Not a picture.")
            .package("plain", "plain", "Plain");

        let discovery = discover(&home.root);
        let looked = |id: &str| {
            let character = discovery.find(id).unwrap();
            let picture = portrait(&home.root, character)
                .map(|picture| (picture.media_type, picture.bytes.len()));

            (character.portrait, picture)
        };

        assert_eq!(
            [
                "named",
                "jpeg",
                "webp",
                "largest",
                "too-large",
                "text",
                "plain",
                "mira"
            ]
            .map(looked),
            [
                (Some("portrait.jpg"), Some(("image/png", png.len()))),
                (Some("portrait.jpeg"), Some(("image/jpeg", jpeg.len()))),
                (Some("portrait.webp"), Some(("image/webp", webp.len()))),
                (Some("portrait.png"), Some(("image/png", largest.len()))),
                (Some("portrait.png"), None),
                (Some("portrait.png"), None),
                (None, None),
                (
                    Some("portrait.png"),
                    Some((
                        "image/png",
                        include_bytes!("../packages/mira/portrait.png").len()
                    ))
                ),
            ]
        );
    }

    #[test]
    fn the_first_package_of_an_id_is_served_and_one_sharing_it_even_by_case_is_reported() {
        for id in ["mira", "Mira"] {
            let home = Home::new();

            home.package(id, id, "Mira Two");

            let discovery = discover(&home.root);

            assert_eq!(ids(&discovery), ["mira", "wren"], "{id}");
            assert_eq!(
                discovery.characters[0].profile.display_name.as_str(),
                "Mira"
            );
            assert_eq!(reported(&discovery), [(home.descriptor(id), Some(id))]);
            assert!(
                said(&discovery)[0].contains("\"mira\", already has this id"),
                "{id}"
            );
        }
    }

    #[test]
    fn a_linked_folder_of_packages_is_followed() {
        let shelf = Home::new();
        let home = Home::new();

        shelf.package("zeta", "zeta", "Zeta");
        home.link("characters", &shelf.path("characters"));

        let discovery = discover(&home.root);

        assert_eq!(ids(&discovery), ["mira", "wren", "zeta"]);
        assert!(discovery.diagnostics.is_empty());
    }

    #[test]
    fn a_character_asked_for_is_found_or_refused_saying_why() {
        let home = Home::new();

        home.package("zeta", "zeta", "Zeta")
            .write("characters/broken/project02.character.json", b"{not json")
            .package("misfiled", "nova", "Nova");

        let discovery = discover(&home.root);
        let refusal = |id| discovery.find(id).unwrap_err().to_string();

        assert_eq!(discovery.find("zeta").unwrap().profile.id.as_str(), "zeta");
        assert_eq!(
            refusal("ghost"),
            "character \"ghost\" was not found; the characters are mira, wren, zeta"
        );
        assert!(refusal("broken").contains("valid JSON (at "));
        assert!(refusal("nova").contains("identity.id \"nova\" (at "));

        let unlisted = Home::new();

        unlisted.write("characters", b"not a folder");

        let discovery = discover(&unlisted.root);

        assert_eq!(discovery.find("mira").unwrap().profile.id.as_str(), "mira");
        assert!(
            discovery
                .find("zeta")
                .unwrap_err()
                .to_string()
                .contains("source is unavailable")
        );
    }

    #[test]
    fn a_folder_of_packages_that_is_there_but_cannot_be_listed_is_diagnosed() {
        let file = Home::new();
        let dangling = Home::new();

        file.write("characters", b"not a folder");
        dangling.link("characters", &dangling.path("moved-away"));

        for home in [file, dangling] {
            let discovery = discover(&home.root);

            assert_eq!(ids(&discovery), ["mira", "wren"]);
            assert_eq!(
                reported(&discovery),
                [(PackageLocation::Home(home.path("characters")), None)]
            );
            assert!(said(&discovery)[0].contains("source is unavailable"));
        }
    }

    /// A world's descriptor of id `id`, with one place.
    fn world_descriptor(id: &str) -> Vec<u8> {
        json!({
            "format": "project02.world.v1",
            "id": id,
            "name": "A World",
            "places": [{"id": "quay", "name": "The Quay"}],
        })
        .to_string()
        .into_bytes()
    }

    /// The file of a plugin of id `id` that tells her nothing.
    fn plugin_file(id: &str) -> Vec<u8> {
        let manifest = json!({
            "format": "project02.world-plugin.v1",
            "id": id,
            "name": id,
            "summary": "A plugin.",
            "version": "1.0.0",
            "icon": "cloud",
            "tint": "blue",
        });

        format!("export const manifest = {manifest};\nexport function tells() {{}}\n").into_bytes()
    }

    #[test]
    fn a_worlds_plugins_are_the_files_beside_its_descriptor_in_name_order_and_a_fault_names_its_file()
     {
        let home = Home::new();
        let world = |folder: &str, plugins: &[(String, Vec<u8>)]| {
            home.write(
                &format!("worlds/{folder}/{WORLD_DESCRIPTOR}"),
                &world_descriptor(folder),
            );

            for (name, bytes) in plugins {
                home.write(&format!("worlds/{folder}/plugins/{name}"), bytes);
            }
        };
        let one = |name: &str, bytes: &[u8]| vec![(name.to_owned(), bytes.to_vec())];

        world(
            "lagoon",
            &[
                ("weather.js".to_owned(), plugin_file("weather")),
                ("Barge.js".to_owned(), plugin_file("barge")),
                ("fishing.JS".to_owned(), plugin_file("fishing")),
                (".DS_Store".to_owned(), b"\0\x01".to_vec()),
            ],
        );
        world("plain", &[]);
        world(
            "crowded",
            &(0..9)
                .map(|index| (format!("{index}.js"), plugin_file(&format!("p{index}"))))
                .collect::<Vec<_>>(),
        );
        world("heavy", &one("barge.js", &vec![b' '; MAX_PLUGIN_BYTES + 1]));
        world("broken", &one("barge.js", b"export function tells( {"));
        world(
            "twice",
            &[
                ("a.js".to_owned(), plugin_file("barge")),
                ("b.js".to_owned(), plugin_file("barge")),
            ],
        );

        let worlds = discover_worlds(&home.root);
        let lagoon = worlds.find(&Identifier::new("lagoon").unwrap()).unwrap();

        assert_eq!(
            worlds
                .worlds
                .iter()
                .map(|world| world.id().as_str())
                .collect::<Vec<_>>(),
            ["lagoon", "plain", "sevenlock", "the-port"]
        );
        assert_eq!(
            lagoon
                .plugins()
                .iter()
                .map(|plugin| plugin.id().as_str())
                .collect::<Vec<_>>(),
            ["barge", "fishing", "weather"]
        );
        assert_eq!(
            worlds
                .diagnostics
                .iter()
                .map(|diagnostic| (diagnostic.location.clone(), diagnostic.folder.as_deref()))
                .collect::<Vec<_>>(),
            [
                ("broken", "plugins/barge.js"),
                ("crowded", "plugins"),
                ("heavy", "plugins/barge.js"),
                ("twice", "plugins/b.js"),
            ]
            .map(|(folder, file)| {
                (
                    PackageLocation::Home(home.path(&format!("worlds/{folder}/{file}"))),
                    Some(folder),
                )
            })
        );

        for (diagnostic, said) in worlds.diagnostics.iter().zip([
            "world package plugins/barge.js is not a plugin: the plugin does not run: it threw \
             SyntaxError",
            "world package plugins must hold 8 plugin files at most",
            "world package plugins/barge.js exceeds the size limit of 256 KiB",
            "world package plugins/b.js is a second plugin \"barge\"",
        ]) {
            let problem = diagnostic.problem.to_string();

            assert!(problem.starts_with(said), "{problem} is not {said}");
        }
    }

    /// The file of a passage titled `title`, which its title brings to mind.
    fn passage_file(title: &str) -> Vec<u8> {
        format!(
            "# {title}\n{}\n\nWhat is known of {title}.\n",
            title.to_lowercase()
        )
        .into_bytes()
    }

    #[test]
    fn a_worlds_lore_is_the_passages_beside_its_descriptor_in_name_order_and_a_fault_names_its_file()
     {
        let home = Home::new();
        let world = |folder: &str, passages: &[(String, Vec<u8>)]| {
            home.write(
                &format!("worlds/{folder}/{WORLD_DESCRIPTOR}"),
                &world_descriptor(folder),
            );

            for (name, bytes) in passages {
                home.write(&format!("worlds/{folder}/lore/{name}"), bytes);
            }
        };
        let one = |name: &str, bytes: &[u8]| vec![(name.to_owned(), bytes.to_vec())];
        let numbered = |count: usize| {
            (0..count)
                .map(|index| (format!("{index:02}.md"), passage_file("A Passage")))
                .collect::<Vec<_>>()
        };
        let mut largest = passage_file("The Charter");

        largest.resize(4 * 1024, b'.');
        world(
            "lagoon",
            &[
                ("the-quay.md".to_owned(), passage_file("The Quay")),
                ("The-Barge.MD".to_owned(), passage_file("The Barge")),
                ("01-charter.md".to_owned(), largest),
                (".DS_Store".to_owned(), b"\0\x01".to_vec()),
            ],
        );
        world("full", &numbered(64));
        world("crowded", &numbered(65));
        world("heavy", &one("the-quay.md", &vec![b' '; 4 * 1024 + 1]));
        world(
            "untitled",
            &one("the-quay.md", b"The quay is by the fourth lock.\n"),
        );

        let worlds = discover_worlds(&home.root);
        let lore = |id: &str| worlds.find(&Identifier::new(id).unwrap()).unwrap().lore();

        assert_eq!(
            worlds
                .worlds
                .iter()
                .map(|world| world.id().as_str())
                .collect::<Vec<_>>(),
            ["full", "lagoon", "sevenlock", "the-port"]
        );
        assert_eq!(
            lore("lagoon")
                .iter()
                .map(|passage| (passage.name(), passage.title()))
                .collect::<Vec<_>>(),
            [
                ("01-charter", "The Charter"),
                ("The-Barge", "The Barge"),
                ("the-quay", "The Quay"),
            ]
        );
        assert_eq!(lore("full").len(), 64);
        assert_eq!(
            worlds
                .diagnostics
                .iter()
                .map(|diagnostic| (diagnostic.location.clone(), diagnostic.folder.as_deref()))
                .collect::<Vec<_>>(),
            [
                ("crowded", "lore"),
                ("heavy", "lore/the-quay.md"),
                ("untitled", "lore/the-quay.md"),
            ]
            .map(|(folder, file)| {
                (
                    PackageLocation::Home(home.path(&format!("worlds/{folder}/{file}"))),
                    Some(folder),
                )
            })
        );

        for (diagnostic, said) in worlds.diagnostics.iter().zip([
            "world package lore must hold 64 passage files at most",
            "world package lore/the-quay.md exceeds the size limit of 4 KiB",
            "world package lore/the-quay.md is not a passage: its first line must be \"# \" and a \
             title of 1 to 64 characters",
        ]) {
            let problem = diagnostic.problem.to_string();

            assert!(problem.starts_with(said), "{problem} is not {said}");
        }
    }
}
