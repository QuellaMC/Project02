use std::error::Error;
use std::fmt;
use std::num::NonZeroU32;
use std::sync::Arc;

use p02_shared::Identifier;
use rusqlite::Connection;
use tokio_util::sync::CancellationToken;

/// Opens one plugin's databases inside its own data directory. Only the
/// store crate implements it: nothing else in the daemon opens a database.
pub trait DatabaseOpener: Send + Sync + fmt::Debug {
    /// Opens `name` at `schema_version`, running `initialize` in one
    /// transaction when the file is new. A file at another version, or a
    /// damaged one, is made anew rather than migrated: a view, which its
    /// plugin builds again, is deleted, and a record, which holds what
    /// nothing else does, is set aside beside it under the name answered.
    ///
    /// # Errors
    ///
    /// [`DatabaseError::Open`] with the failure that stopped it.
    fn open(
        &self,
        name: &Identifier,
        kind: DatabaseKind,
        schema_version: NonZeroU32,
        initialize: &dyn Fn(&Connection) -> rusqlite::Result<()>,
    ) -> Result<OpenedDatabase, DatabaseError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatabaseKind {
    View,
    Record,
}

#[derive(Debug)]
pub struct OpenedDatabase {
    pub connection: Connection,
    pub set_aside: Option<String>,
}

/// The databases a hook may open: the plugin's own, through the store.
/// Opening one is the capability call, checked against the hook's token;
/// the connection is then the plugin's to keep, beyond the hook that opened
/// it, and it is rusqlite's whole. A plugin is first-party code compiled
/// into the daemon, so what it runs on its connection is its own work:
/// reviewed like the rest of its code, cooperative like the rest of its
/// work, and not narrowed at run time.
#[derive(Clone, Debug)]
pub struct PluginDatabase {
    opener: Arc<dyn DatabaseOpener>,
    cancellation: CancellationToken,
}

/// Why a database did not open.
#[derive(Debug, thiserror::Error)]
pub enum DatabaseError {
    #[error("the hook was cancelled, so it opens no database")]
    Cancelled,
    #[error("the plugin database could not be opened")]
    Open(#[source] Box<dyn Error + Send + Sync>),
}

impl PluginDatabase {
    pub(crate) fn new(opener: Arc<dyn DatabaseOpener>, cancellation: CancellationToken) -> Self {
        Self {
            opener,
            cancellation,
        }
    }

    /// # Errors
    ///
    /// [`DatabaseError::Cancelled`] when the hook was cancelled, or the
    /// opener's error.
    pub fn open(
        &self,
        name: &Identifier,
        kind: DatabaseKind,
        schema_version: NonZeroU32,
        initialize: impl Fn(&Connection) -> rusqlite::Result<()>,
    ) -> Result<OpenedDatabase, DatabaseError> {
        if self.cancellation.is_cancelled() {
            return Err(DatabaseError::Cancelled);
        }

        self.opener.open(name, kind, schema_version, &initialize)
    }
}
