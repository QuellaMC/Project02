//! The catalog of a character's turn log, `turn-log/sessions.jsonl`: one
//! row per session, rewritten whole under its lock, beside one directory
//! per session. The two must agree: a directory holding evidence that the
//! catalog does not list is a session lost, never one to read past. A row
//! that is no session row, or lists a session again, is skipped, and the
//! next rewrite leaves it out.

use std::collections::BTreeMap;
use std::io;
use std::num::NonZeroU64;
use std::path::Path;

use p02_core::{SessionId, Timestamp};
use p02_shared::{
    PathEntry, create_directories, create_directory, describe_entry, list_directory,
    remove_directory, remove_file, write_file_atomically,
};
use serde::{Deserialize, Serialize};

use crate::character_data::CharacterData;
use crate::error::StorageError;
use crate::jsonl::{SkippedLines, committed_lines, holds_a_line, read_coherently, read_lines};
use crate::layout::{EntryKind, FINDER_METADATA, RAW_EVENTS_FILE};
use crate::lock::{Resource, with_lock};
use crate::log::{SessionLog, SessionWriter};

/// A session the catalog lists.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionEntry {
    session_id: SessionId,
    created_at: Timestamp,
}

impl SessionEntry {
    #[must_use]
    pub fn session_id(&self) -> &SessionId {
        &self.session_id
    }

    #[must_use]
    pub fn created_at(&self) -> &Timestamp {
        &self.created_at
    }
}

/// A character's sessions as her catalog lists them, oldest first, and
/// the lines of the catalog its read skipped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionCatalog {
    pub sessions: Vec<SessionEntry>,
    /// The rows that were no session row, or listed a session again.
    pub skipped_lines: SkippedLines,
}

type Catalog = BTreeMap<SessionId, SessionEntry>;

/// A catalog's rows as read: the sessions they list, and the rows skipped.
#[derive(Default)]
struct Rows {
    listed: Catalog,
    skipped: SkippedLines,
}

impl CharacterData {
    /// Every session the catalog lists, oldest first.
    ///
    /// # Errors
    ///
    /// [`StorageError`] when the catalog cannot be read or does not agree
    /// with the session directories: a session it lists whose directory is
    /// missing or not real, or a directory holding evidence that it does
    /// not list.
    pub fn sessions(&self) -> Result<SessionCatalog, StorageError> {
        let rows = self.read_catalog()?;

        Ok(SessionCatalog {
            sessions: rows.listed.into_values().collect(),
            skipped_lines: rows.skipped,
        })
    }

    /// The session `id`, as its row says, whatever the directories of other
    /// sessions hold.
    ///
    /// # Errors
    ///
    /// [`StorageError::SessionNotFound`] when no row names it,
    /// [`StorageError::UncataloguedSession`] when none does but its directory
    /// holds evidence, and an error when its directory is missing or not
    /// real.
    pub fn session(&self, id: &SessionId) -> Result<SessionEntry, StorageError> {
        let path = self.catalog_path();

        read_coherently(&path, || self.agreeing_row(&path, id)).map(|(_, entry)| entry)
    }

    /// The newest session of her turn log, if it has one.
    ///
    /// # Errors
    ///
    /// An error of [`CharacterData::sessions`].
    pub fn latest_segment(&self) -> Result<Option<SessionEntry>, StorageError> {
        Ok(newest(&self.read_catalog()?.listed).cloned())
    }

    /// Makes the first session of her turn log, `<character>.1`, and hands
    /// back its writer: a session is listed and its writer taken under one
    /// lock. When the writer cannot be taken, the row is taken back before
    /// the error leaves.
    ///
    /// # Errors
    ///
    /// [`StorageError::SessionExists`] when it was made before, or an error
    /// of [`CharacterData::sessions`], of the writes or of
    /// [`SessionLog::writer`].
    pub fn create_session(&self) -> Result<SessionWriter, StorageError> {
        let log = self.session_log(&SessionId::new(self.character().clone(), NonZeroU64::MIN));

        self.with_catalog(|catalog| {
            if catalog.contains_key(log.session_id()) {
                return Err(StorageError::SessionExists(log.session_id().clone()));
            }

            self.insert(catalog, log)
        })
    }

    /// Makes the session after `from`, which must be the newest of her turn
    /// log, and hands back its writer: the writer of `from` asks for it, so
    /// none comes after one still being written, and the number is chosen,
    /// the session listed and its writer taken under one lock. When the
    /// writer cannot be taken, the row is taken back before the error
    /// leaves.
    ///
    /// # Errors
    ///
    /// [`StorageError::NotLatestSegment`] when `from` is not the newest
    /// session of her turn log, or an error of [`CharacterData::sessions`],
    /// of the writes or of [`SessionLog::writer`].
    pub fn continue_session(&self, from: &SessionId) -> Result<SessionWriter, StorageError> {
        let next = SessionId::new(self.character().clone(), from.segment().saturating_add(1));
        let log = self.session_log(&next);

        self.with_catalog(|catalog| {
            if newest(catalog).map(SessionEntry::session_id) != Some(from) {
                return Err(StorageError::NotLatestSegment(from.clone()));
            }

            self.insert(catalog, log)
        })
    }

    /// Removes session `id`, which must hold no evidence and be the newest
    /// of her turn log, so the sessions left run unbroken from the first;
    /// for its writer, whose lease keeps every append out while it goes.
    /// The catalog row goes first; a directory left behind reads as an
    /// interrupted start.
    pub(crate) fn discard_empty_session(&self, id: &SessionId) -> Result<(), StorageError> {
        self.with_catalog(|catalog| {
            if newest(catalog).map(SessionEntry::session_id) != Some(id) {
                return Err(StorageError::NotLatestSegment(id.clone()));
            }

            catalog.remove(id);

            let directory = self.sessions_root().join(id.to_string());

            if holds_evidence(&directory)? {
                return Err(StorageError::SessionNotEmpty(id.clone()));
            }

            self.rewrite(catalog)?;

            for leftover in [RAW_EVENTS_FILE, FINDER_METADATA] {
                let path = directory.join(leftover);

                remove_file(&path).map_err(StorageError::write(&path))?;
            }

            remove_directory(&directory).map_err(StorageError::write(&directory))
        })
    }

    fn with_catalog<T>(
        &self,
        work: impl FnOnce(&mut Catalog) -> Result<T, StorageError>,
    ) -> Result<T, StorageError> {
        let locks = self.locks_root();

        with_lock(&locks, &Resource::SessionCatalog, || {
            let mut catalog = self.read_catalog()?.listed;

            work(&mut catalog)
        })
    }

    /// The catalog as the directories agree with it, both as they were at
    /// one moment, so a session made or discarded while they are read is
    /// never taken for damage.
    fn read_catalog(&self) -> Result<Rows, StorageError> {
        let path = self.catalog_path();

        read_coherently(&path, || self.agreeing_catalog(&path)).map(|(_, rows)| rows)
    }

    /// Row `id` of the catalog at `path` as its directory agrees with it,
    /// read once.
    fn agreeing_row(&self, path: &Path, id: &SessionId) -> Result<SessionEntry, StorageError> {
        let found = rows(path)?.listed.remove(id);
        let directory = self.sessions_root().join(id.to_string());

        let Some(entry) = found else {
            return Err(if holds_evidence(&directory)? {
                StorageError::UncataloguedSession { path: directory }
            } else {
                StorageError::SessionNotFound(id.clone())
            });
        };

        check_session_directory(&directory)?;
        Ok(entry)
    }

    /// The catalog at `path` as the directories agree with it, read once.
    /// A catalog that is missing or empty while directories hold evidence
    /// is a catalog lost.
    fn agreeing_catalog(&self, path: &Path) -> Result<Rows, StorageError> {
        let rows = rows(path)?;
        let catalog = &rows.listed;
        let sessions_root = self.sessions_root();
        let entries = match list_directory(&sessions_root) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(source) => {
                return Err(StorageError::Read {
                    path: sessions_root,
                    source,
                });
            }
        };

        for (name, entry) in entries {
            if name == FINDER_METADATA {
                continue;
            }

            let directory = sessions_root.join(&name);
            let listed = name
                .to_str()
                .and_then(|name| SessionId::parse(name).ok())
                .is_some_and(|id| catalog.contains_key(&id));

            if !matches!(entry, PathEntry::Directory) {
                if listed {
                    return Err(StorageError::NotReal {
                        path: directory,
                        expected: EntryKind::Directory,
                    });
                }

                continue;
            }

            if !listed && holds_evidence(&directory)? {
                return Err(if catalog.is_empty() {
                    StorageError::MissingCatalog {
                        path: path.to_path_buf(),
                    }
                } else {
                    StorageError::UncataloguedSession { path: directory }
                });
            }
        }

        for id in catalog.keys() {
            check_session_directory(&sessions_root.join(id.to_string()))?;
        }

        Ok(rows)
    }

    /// Lists the session of `log` and makes its directory, or takes over one
    /// an interrupted start left empty, then takes its writer. A listing
    /// that fails leaves the directory it made, as an interrupted start
    /// does; when the writer cannot be taken, the row is taken back, so no
    /// session is left listed that nobody writes, unless taking its row back
    /// fails as well, which leaves it listed and empty, as a crash before its
    /// first record would.
    fn insert(
        &self,
        catalog: &mut Catalog,
        log: SessionLog,
    ) -> Result<SessionWriter, StorageError> {
        let id = log.session_id().clone();
        let sessions_root = self.sessions_root();
        let directory = sessions_root.join(id.to_string());

        if holds_evidence(&directory)? {
            return Err(StorageError::UncataloguedSession { path: directory });
        }

        create_directories(&sessions_root).map_err(StorageError::write(&sessions_root))?;

        match create_directory(&directory) {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                check_session_directory(&directory)?;
            }
            made => made.map_err(StorageError::write(&directory))?,
        }

        let entry = SessionEntry {
            session_id: id.clone(),
            created_at: Timestamp::now(),
        };

        catalog.insert(id.clone(), entry);
        self.rewrite(catalog)?;

        log.writer().or_else(|error| {
            catalog.remove(&id);
            self.rewrite(catalog)?;
            Err(error)
        })
    }

    fn rewrite(&self, catalog: &Catalog) -> Result<(), StorageError> {
        let mut content = Vec::new();

        for row in catalog.values() {
            serde_json::to_writer(&mut content, row)
                .expect("a row of plain fields always serializes");
            content.push(b'\n');
        }

        let path = self.catalog_path();

        write_file_atomically(&path, &content).map_err(StorageError::write(path))
    }
}

/// The newest session the catalog lists.
fn newest(catalog: &Catalog) -> Option<&SessionEntry> {
    catalog
        .values()
        .max_by_key(|entry| entry.session_id.segment())
}

/// The rows of the catalog at `path`: the first row of each session, and
/// every other committed row skipped.
fn rows(path: &Path) -> Result<Rows, StorageError> {
    let content = read_lines(path)?;
    let mut rows = Rows::default();

    for (line, bytes) in committed_lines(&content) {
        match serde_json::from_slice::<SessionEntry>(bytes) {
            Ok(entry) if !rows.listed.contains_key(&entry.session_id) => {
                rows.listed.insert(entry.session_id.clone(), entry);
            }
            _ => rows.skipped.push(line),
        }
    }

    Ok(rows)
}

fn check_session_directory(directory: &Path) -> Result<(), StorageError> {
    match describe_entry(directory) {
        PathEntry::Directory => Ok(()),
        PathEntry::Absent => Err(StorageError::MissingSessionDirectory {
            path: directory.to_path_buf(),
        }),
        PathEntry::Unreadable(source) => Err(StorageError::Read {
            path: directory.to_path_buf(),
            source,
        }),
        PathEntry::File | PathEntry::Link | PathEntry::Other => Err(StorageError::NotReal {
            path: directory.to_path_buf(),
            expected: EntryKind::Directory,
        }),
    }
}

/// Whether a session directory holds what a session leaves: anything but
/// Finder's metadata and a log that never committed a line, which is what
/// a start or a discard a crash interrupted leaves.
pub(crate) fn holds_evidence(directory: &Path) -> Result<bool, StorageError> {
    let entries = match list_directory(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(source) => {
            return Err(StorageError::Read {
                path: directory.to_path_buf(),
                source,
            });
        }
    };

    for (name, entry) in entries {
        if name == FINDER_METADATA {
            continue;
        }

        if name != RAW_EVENTS_FILE || !matches!(entry, PathEntry::File) {
            return Ok(true);
        }

        if holds_a_line(&read_lines(&directory.join(RAW_EVENTS_FILE))?) {
            return Ok(true);
        }
    }

    Ok(false)
}
