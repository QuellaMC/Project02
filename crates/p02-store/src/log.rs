//! A session's log, `turn-log/<session>/raw-events.jsonl`: one record per
//! line, appended and never rewritten. Reading it replays every committed
//! line, skipping one that is no record or does not fit, so a damaged line
//! costs only itself; writing it takes the session's writer lease, which
//! one writer holds at a time.

use std::path::PathBuf;

use p02_core::SessionId;
use p02_shared::{PathEntry, append_line, describe_entry};

use crate::character_data::CharacterData;
use crate::error::StorageError;
use crate::jsonl::{committed_lines, read_coherently, read_lines};
use crate::layout::{EntryKind, RAW_EVENTS_FILE};
use crate::lock::{Lease, Resource, acquire};
use crate::record::LogRecord;
use crate::replay::SessionReplay;

/// One session of a character's turn log: each of its messages is said by
/// her or by the person.
#[derive(Clone, Debug)]
pub struct SessionLog {
    data: CharacterData,
    session: SessionId,
}

/// A session's log while its writer lease is held: what has replayed so
/// far, and the appends that follow it.
#[derive(Debug)]
#[must_use = "a writer holds its session's lease until it is released"]
pub struct SessionWriter {
    log: SessionLog,
    lease: Lease,
    replay: Option<SessionReplay>,
}

/// A log as it was read: its replay, and each committed line, where it
/// ends and the record of it the replay took, if it took one.
#[derive(Debug)]
pub(crate) struct ReadLog {
    replay: SessionReplay,
    lines: Vec<(usize, Option<usize>)>,
}

impl CharacterData {
    /// The log of session `session` of her turn log, which her catalog
    /// must list for it to be read or written.
    #[must_use]
    pub fn session_log(&self, session: &SessionId) -> SessionLog {
        SessionLog {
            data: self.clone(),
            session: session.clone(),
        }
    }
}

impl SessionLog {
    #[must_use]
    pub fn session_id(&self) -> &SessionId {
        &self.session
    }

    /// The session as its log has it, every committed line replayed and
    /// each one that is no record or does not fit skipped.
    ///
    /// # Errors
    ///
    /// [`StorageError`] when the catalog does not list the session, its
    /// directory or log is missing or not real, or the log changed while it
    /// was read twice over.
    pub fn read(&self) -> Result<SessionReplay, StorageError> {
        Ok(self.read_log()?.replay)
    }

    /// The log as [`SessionLog::read`] reads it, with where each line ends.
    pub(crate) fn read_log(&self) -> Result<ReadLog, StorageError> {
        self.data.session(&self.session)?;
        self.load()
    }

    /// The session's writer: its lease, refused at once while another
    /// writer holds it, and its log, read.
    ///
    /// # Errors
    ///
    /// [`StorageError::Busy`] while another writer holds the session, or an
    /// error of [`SessionLog::read`].
    pub fn writer(self) -> Result<SessionWriter, StorageError> {
        let lease = acquire(&[(
            &self.data.locks_root(),
            &Resource::SessionWriter(&self.session),
        )])?;

        match self.data.session(&self.session).and_then(|_| self.load()) {
            Ok(read) => Ok(SessionWriter {
                log: self,
                lease,
                replay: Some(read.replay),
            }),
            Err(error) => {
                lease.release();
                Err(error)
            }
        }
    }

    fn directory(&self) -> PathBuf {
        self.data.sessions_root().join(self.session.to_string())
    }

    fn path(&self) -> PathBuf {
        self.directory().join(RAW_EVENTS_FILE)
    }

    fn load(&self) -> Result<ReadLog, StorageError> {
        let directory = self.directory();

        match describe_entry(&directory) {
            PathEntry::Directory => {}
            PathEntry::Absent => {
                return Err(StorageError::MissingSessionDirectory { path: directory });
            }
            PathEntry::Unreadable(source) => {
                return Err(StorageError::Read {
                    path: directory,
                    source,
                });
            }
            PathEntry::File | PathEntry::Link | PathEntry::Other => {
                return Err(StorageError::NotReal {
                    path: directory,
                    expected: EntryKind::Directory,
                });
            }
        }

        let path = self.path();

        match describe_entry(&path) {
            PathEntry::File => {}
            // A log is made by its first record, so only the newest session
            // is without one: a session a later one continues took records,
            // and one whose log is gone lost them.
            PathEntry::Absent => {
                let newest = self
                    .data
                    .latest_segment()?
                    .is_none_or(|entry| *entry.session_id() == self.session);

                if !newest {
                    return Err(StorageError::MissingLog { path });
                }
            }
            PathEntry::Unreadable(source) => return Err(StorageError::Read { path, source }),
            PathEntry::Directory | PathEntry::Link | PathEntry::Other => {
                return Err(StorageError::NotReal {
                    path,
                    expected: EntryKind::File,
                });
            }
        }

        let content = read_coherently(&path, || read_lines(&path))?;

        Ok(ReadLog::of(&content))
    }
}

impl ReadLog {
    /// The log as the committed lines of `content` replay.
    fn of(content: &[u8]) -> Self {
        let mut replay = SessionReplay::default();
        let mut lines = Vec::new();
        let mut end = 0;

        for (line, bytes) in committed_lines(content) {
            end += bytes.len() + 1;

            let taken = replay
                .read_line(line, bytes)
                .then(|| replay.records().len() - 1);

            lines.push((end, taken));
        }

        Self { replay, lines }
    }

    /// Each committed line, oldest first: where it ends, just past its
    /// newline, and the record of it the replay took, none when it skipped
    /// the line.
    pub(crate) fn lines(&self) -> impl Iterator<Item = (usize, Option<&LogRecord>)> {
        self.lines
            .iter()
            .map(|(end, taken)| (*end, taken.map(|index| &self.replay.records()[index])))
    }
}

impl SessionWriter {
    #[must_use]
    pub fn session_id(&self) -> &SessionId {
        self.log.session_id()
    }

    /// # Errors
    ///
    /// An error of [`SessionLog::read`], when an append failed and the log
    /// is read again.
    pub fn replay(&mut self) -> Result<&SessionReplay, StorageError> {
        Ok(self.replayed()?)
    }

    /// Appends `record` after the log's last whole line, once the replay
    /// takes it: what a crash left after the last line is cut first. The
    /// line is not flushed to disk; it counts once its newline is there.
    ///
    /// # Errors
    ///
    /// [`StorageError::Refused`] when the record does not fit the log,
    /// [`StorageError::Write`] when the append failed, which may have left
    /// part of the line for the next append to cut, or an error of reading
    /// the log again.
    pub fn append(&mut self, record: LogRecord) -> Result<(), StorageError> {
        let line = record.to_line();
        let path = self.log.path();

        self.replayed()?
            .apply(record)
            .map_err(StorageError::Refused)?;

        // Taken in before it lands, so a failed write leaves memory ahead of
        // the file: the log is read again before anything else.
        if let Err(source) = append_line(&path, line.as_bytes()) {
            self.replay = None;
            return Err(StorageError::Write { path, source });
        }

        Ok(())
    }

    /// Releases the session's lease.
    pub fn release(self) {
        self.lease.release();
    }

    /// Discards the session, which must hold no evidence and be the newest
    /// of her turn log: the rollback of a continuation whose first record
    /// never landed, or the session an interrupted one left.
    /// Only its writer discards a session, so nothing is appended while it
    /// goes; the lease is released after, whatever the discard came to.
    ///
    /// # Errors
    ///
    /// [`StorageError::SessionNotEmpty`] when the session holds evidence,
    /// [`StorageError::NotLatestSegment`] when a later session follows it,
    /// or an error of [`CharacterData::sessions`] or of the writes.
    pub fn discard(self) -> Result<(), StorageError> {
        let discarded = self.log.data.discard_empty_session(&self.log.session);

        self.lease.release();
        discarded
    }

    fn replayed(&mut self) -> Result<&mut SessionReplay, StorageError> {
        let replay = match self.replay.take() {
            Some(replay) => replay,
            None => self.log.load()?.replay,
        };

        Ok(self.replay.insert(replay))
    }
}
