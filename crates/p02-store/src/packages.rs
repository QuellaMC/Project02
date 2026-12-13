//! A character's package in the home, `characters/<id>/`, as a person adds,
//! updates or removes her: her package's files written whole or removed
//! while the locks a settings write for her takes are held, her descriptor
//! first to go and last to come, and never through a link; and the world
//! her file brings, with its plugins and its lore, written among the
//! home's, `worlds/<id>/`, before her descriptor when no package of that
//! world is here, its own descriptor last, and never replaced or added to.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use p02_characters::{
    DESCRIPTION_FOLDER, HOME_PACKAGES, HOME_WORLDS, OfferedPackage, OfferedWorld,
    PACKAGE_DESCRIPTOR, WORLD_DESCRIPTOR, is_bundled_world, is_package_file,
};
use p02_shared::{
    Identifier, PathEntry, create_directories, describe_entry, list_directory, remove_directory,
    remove_file, temporary_target, write_file_atomically,
};

use crate::error::StorageError;
use crate::home::{Home, SettingsDocument, check_real};
use crate::layout::{EntryKind, FINDER_METADATA};

/// A character's package in the home while the locks of her settings are
/// held: the one way to write or remove it.
#[derive(Debug)]
pub struct HeldPackage {
    packages: PathBuf,
    folder: PathBuf,
    description: PathBuf,
    descriptor: PathBuf,
    worlds: PathBuf,
}

impl Home {
    /// Runs `work` on `character`'s package in the home, holding the locks
    /// a settings write for her takes, the home's document's and her
    /// overlay's, and releases them whatever `work` comes to: two windows,
    /// or an add and a removal, take turns, and what `work` reads of the
    /// home's packages stays so while it writes. A lock another holds is
    /// waited for as [`Home::lock_settings`] waits for it.
    ///
    /// # Errors
    ///
    /// [`StorageError`] when the home is refused or a lock is not had.
    pub fn with_package<T>(
        &self,
        character: &Identifier,
        wait: Duration,
        work: impl FnOnce(&HeldPackage) -> T,
    ) -> Result<T, StorageError> {
        self.check()?;

        let lease = self.lock_settings(
            &[SettingsDocument::Home, SettingsDocument::Overlay(character)],
            wait,
        )?;
        let packages = self.root().join(HOME_PACKAGES);
        let folder = packages.join(character.as_str());
        let done = work(&HeldPackage {
            description: folder.join(DESCRIPTION_FOLDER),
            descriptor: folder.join(PACKAGE_DESCRIPTOR),
            folder,
            packages,
            worlds: self.root().join(HOME_WORLDS),
        });

        lease.release();
        Ok(done)
    }
}

impl HeldPackage {
    /// Replaces her package with `package`, whole: the world it brings is
    /// written first, as [`HeldPackage::bring`] writes it; then her
    /// descriptor goes, then the rest of her package, and then each file of
    /// `package` is written whole and owner-only, her descriptor last. A
    /// crash leaves her package as it was, or her folder without a
    /// descriptor, which discovery reports. Her folder, and the home's
    /// folder of packages, are made where they are absent. A folder or a
    /// descriptor that is there but is no real one, a link among them, is
    /// refused, and nothing is written through it; her folder, made for a
    /// write that fails, is taken back.
    ///
    /// # Errors
    ///
    /// [`StorageError`] for an entry refused, or a world that could not be
    /// written, her package as it was; or for a write that failed, her
    /// folder left without a descriptor.
    pub fn write(&self, package: &OfferedPackage) -> Result<(), StorageError> {
        self.check_real()?;

        if let Some(world) = &package.world {
            self.bring(world)?;
        }

        let made = matches!(describe_entry(&self.folder), PathEntry::Absent);
        let written = remove_file(&self.descriptor)
            .map_err(StorageError::write(&self.descriptor))
            .and_then(|()| self.remove_rest())
            .and_then(|()| write_whole(&self.folder, package.files(), PACKAGE_DESCRIPTOR));

        if written.is_err() && made && self.remove_rest().is_ok() {
            remove_if_left_over(&self.folder);
        }

        written
    }

    /// Writes `world`, the world her file brings, its plugins and its
    /// passages and then its descriptor, each whole and owner-only, to its
    /// folder among the home's world packages, made where it is absent,
    /// when no package of that world is here: none comes with the app, and
    /// none is in its folder, whether it reads or not, so that one there is
    /// never replaced nor added to. A folder that is there but is no real
    /// one, a link among them, is refused, and nothing is written through
    /// it; its folder, made for a write that fails, is taken back with the
    /// folders in it.
    fn bring(&self, world: &OfferedWorld) -> Result<(), StorageError> {
        let id = world.definition.id();
        let folder = self.worlds.join(id.as_str());

        if is_bundled_world(id)
            || !matches!(
                describe_entry(&folder.join(WORLD_DESCRIPTOR)),
                PathEntry::Absent
            )
        {
            return Ok(());
        }

        let inner = folders_in(&folder, world.files());

        check_real(&self.worlds, EntryKind::Directory)?;
        check_real(&folder, EntryKind::Directory)?;

        for path in &inner {
            check_real(path, EntryKind::Directory)?;
        }

        let made = matches!(describe_entry(&folder), PathEntry::Absent);
        let written = write_whole(&folder, world.files(), WORLD_DESCRIPTOR);

        if written.is_err() && made {
            for (name, _) in world.files() {
                let _ = remove_file(&path_in(&folder, name));
            }

            for path in &inner {
                remove_if_left_over(path);
            }

            remove_if_left_over(&folder);
        }

        written
    }

    /// Removes her descriptor, which removes her, and then the rest of her
    /// package, and her folder when nothing of the person's is left in it.
    /// A link is refused as a write refuses it, so nothing outside her
    /// folder is touched, and the world her file brought stays.
    ///
    /// # Errors
    ///
    /// [`StorageError`] for an entry refused or a descriptor that could not
    /// be removed, her package as it was.
    pub fn remove(&self) -> Result<(), StorageError> {
        self.check_real()?;

        remove_file(&self.descriptor).map_err(StorageError::write(&self.descriptor))?;

        // She is gone with her descriptor. What cannot be taken after it is
        // left, and discovery reports her folder as a package without one,
        // so the person sees it.
        if self.remove_rest().is_ok() {
            remove_if_left_over(&self.folder);
        }

        Ok(())
    }

    /// Removes the rest of her package once her descriptor is gone: the
    /// files of `description/`, and `description/` when nothing of the
    /// person's is left in it; then her portraits.
    fn remove_rest(&self) -> Result<(), StorageError> {
        for path in package_files(&self.description, &format!("{DESCRIPTION_FOLDER}/"))? {
            remove_file(&path).map_err(StorageError::write(&path))?;
        }

        remove_if_left_over(&self.description);

        for path in package_files(&self.folder, "")? {
            remove_file(&path).map_err(StorageError::write(&path))?;
        }

        Ok(())
    }

    /// Refuses each entry from the home's folder of packages down to her
    /// descriptor and her description's folder that is there but is not the
    /// real directory or file it must be: a link would carry a write, or a
    /// removal, outside her folder.
    fn check_real(&self) -> Result<(), StorageError> {
        check_real(&self.packages, EntryKind::Directory)?;
        check_real(&self.folder, EntryKind::Directory)?;
        check_real(&self.description, EntryKind::Directory)?;
        check_real(&self.descriptor, EntryKind::File)
    }
}

/// Writes each of a package's `files`, each named by its path in `folder`,
/// whole and owner-only, the folders it is in made where they are absent,
/// and `descriptor` last.
fn write_whole<'f>(
    folder: &Path,
    files: impl Iterator<Item = (&'f str, &'f [u8])>,
    descriptor: &str,
) -> Result<(), StorageError> {
    let (descriptor, rest): (Vec<_>, Vec<_>) = files.partition(|(name, _)| *name == descriptor);

    for (name, bytes) in rest.into_iter().chain(descriptor) {
        let path = path_in(folder, name);

        if let Some(parent) = path.parent() {
            create_directories(parent).map_err(StorageError::write(parent))?;
        }

        write_file_atomically(&path, bytes).map_err(StorageError::write(&path))?;
    }

    Ok(())
}

/// Where `name`, a path in a package's folder with `/` between a folder and
/// what it holds, is in `folder`.
fn path_in(folder: &Path, name: &str) -> PathBuf {
    name.split('/')
        .fold(folder.to_path_buf(), |path, part| path.join(part))
}

/// The folders in `folder` that a package's `files`, each named by its path
/// there, are in.
fn folders_in<'f>(
    folder: &Path,
    files: impl Iterator<Item = (&'f str, &'f [u8])>,
) -> BTreeSet<PathBuf> {
    files
        .filter_map(|(name, _)| Some(path_in(folder, name.rsplit_once('/')?.0)))
        .collect()
}

/// The paths of her package's files that `folder` holds, each named in her
/// folder by `within`, the path of `folder` there, and its own name: a
/// folder among them is the person's.
fn package_files(folder: &Path, within: &str) -> Result<Vec<PathBuf>, StorageError> {
    let entries = match list_directory(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(StorageError::read(folder)(error)),
    };

    Ok(entries
        .into_iter()
        .filter(|(name, entry)| {
            !matches!(entry, PathEntry::Directory)
                && name
                    .to_str()
                    .is_some_and(|name| is_package_file(&format!("{within}{name}")))
        })
        .map(|(name, _)| folder.join(name))
        .collect())
}

/// Removes `folder` when nothing is left in it but what Finder, or a writer
/// that died, left there; a folder that holds anything else, or cannot be
/// taken, is left as it is.
fn remove_if_left_over(folder: &Path) {
    if let Ok(entries) = list_directory(folder)
        && entries.iter().all(|(name, entry)| leftover(name, entry))
    {
        for (name, _) in entries {
            let _ = remove_file(&folder.join(name));
        }

        let _ = remove_directory(folder);
    }
}

/// What a folder of her package may hold that is no one's: what Finder
/// leaves in every folder it shows, and the temporary a writer that died
/// left.
fn leftover(name: &OsStr, entry: &PathEntry) -> bool {
    matches!(entry, PathEntry::File)
        && (name == FINDER_METADATA || temporary_target(name).is_some())
}
