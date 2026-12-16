use std::path::Path;
use std::time::Duration;

use p02_shared::{Identifier, write_file_atomically};
use p02_store::{CharacterData, Home, SettingsDocument, StorageError};
use serde_json::{Map, Value};

use crate::document::encode;
use crate::resolve::{Overlay, Written, WrittenOverlay};

pub(crate) fn with_home<T>(
    home: &Home,
    wait: Duration,
    work: impl FnOnce(Written) -> Result<T, StorageError>,
) -> Result<T, StorageError> {
    locked(home, &[SettingsDocument::Home], wait, || {
        work(Written::read(home)?)
    })
}

pub(crate) fn with_character<T>(
    home: &Home,
    character: &Identifier,
    wait: Duration,
    work: impl FnOnce(Written, WrittenOverlay) -> Result<T, StorageError>,
) -> Result<T, StorageError> {
    locked(
        home,
        &[SettingsDocument::Home, SettingsDocument::Overlay(character)],
        wait,
        || work(Written::read(home)?, WrittenOverlay::read(home, character)?),
    )
}

fn locked<T>(
    home: &Home,
    documents: &[SettingsDocument<'_>],
    wait: Duration,
    work: impl FnOnce() -> Result<T, StorageError>,
) -> Result<T, StorageError> {
    home.check()?;

    let lease = home.lock_settings(documents, wait)?;
    let result = work();

    lease.release();
    result
}

/// The caller holds the lock of the document at `path`, and for a
/// character's overlay has made her data directory.
pub(crate) fn write(path: &Path, document: &Map<String, Value>) -> Result<(), StorageError> {
    write_file_atomically(path, &encode(document)).map_err(|source| StorageError::Write {
        path: path.to_path_buf(),
        source,
    })
}

/// Called under the locks of [`with_character`]. Her file is written before
/// her package's version is recorded, so a crash between the two merges
/// again what is still missing.
pub(crate) fn settle(home: &Home, overlay: &mut Overlay) -> Result<CharacterData, StorageError> {
    let mut data = CharacterData::ensure(home, &overlay.character)?;

    if overlay.read.raw() != overlay.written.raw() {
        write(&overlay.path, overlay.read.raw())?;
        overlay.written = overlay.read.clone();
    }

    if let Some(version) = overlay.merges.take()
        && data.package_version() != Some(&version)
    {
        data.record_package_version(version)?;
    }

    Ok(data)
}
