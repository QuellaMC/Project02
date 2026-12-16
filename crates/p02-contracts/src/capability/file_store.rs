use std::error::Error;
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::Value;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

/// How much a text file of a plugin's store holds, in KiB of UTF-8.
pub const TEXT_FILE_KIB: usize = 256;

/// One plugin's durable files, under a lease that shuts out every other
/// holder, in this process or another. The store crate implements it.
pub trait FileStoreBackend: Send + Sync + fmt::Debug {
    /// Takes the lease, waiting no later than `deadline`; the lease is held
    /// until the returned files are dropped.
    fn lease(&self, deadline: std::time::Instant) -> Result<Box<dyn LeasedFiles + '_>, StoreError>;
}

/// The store's files while its lease is held. Paths are relative to the
/// store, and the store refuses one that leaves it or names its own files.
pub trait LeasedFiles: fmt::Debug {
    fn read_json(&self, path: &str) -> Result<Option<Value>, StoreError>;

    fn read_jsonl(&self, path: &str) -> Result<Vec<Value>, StoreError>;

    /// A text file whole, or `None` when there is none at `path`.
    fn read_text(&self, path: &str) -> Result<Option<String>, StoreError>;

    /// Replaces a document whole, so a crash leaves the old one or the new.
    fn write_json(&mut self, path: &str, value: &Value) -> Result<(), StoreError>;

    fn append_jsonl(&mut self, path: &str, value: &Value) -> Result<(), StoreError>;

    /// Replaces a text file whole, so a crash leaves the old text or the
    /// new.
    fn write_text(&mut self, path: &str, text: &str) -> Result<(), StoreError>;

    /// Removes a document or a text file; a log is only appended to. Nothing
    /// at `path` is no failure, so a removal a crash cut short can be done
    /// again.
    fn remove(&mut self, path: &str) -> Result<(), StoreError>;
}

/// Whether a hook may change the store it reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreAccess {
    ReadOnly,
    ReadWrite,
}

/// A plugin's store as one hook holds it. Every call is checked before it
/// acts: none once the hook is cancelled, and no write or removal once the
/// hook has settled or when it may only read.
#[derive(Clone, Debug)]
pub struct FileStore {
    backend: Arc<dyn FileStoreBackend>,
    access: StoreAccess,
    deadline: Instant,
    cancellation: CancellationToken,
    writes_open: Arc<AtomicBool>,
}

/// The host's hold on a hook's writes. Dropping it ends every later write
/// through any copy of the store, when the hook settles and on every other
/// way out. A plugin never has one.
#[derive(Debug)]
#[must_use = "dropping the hold ends the hook's writes at once"]
pub struct WriteHold(Arc<AtomicBool>);

impl Drop for WriteHold {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// Why a store call did not happen or did not succeed.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("the hook was cancelled, so its plugin store takes no more calls")]
    Cancelled,
    #[error("plugin store writes are not allowed for this hook")]
    ReadOnly,
    #[error("plugin store writes are no longer allowed after hook completion")]
    WritesRevoked,
    #[error("the plugin store failed")]
    Store(#[source] Box<dyn Error + Send + Sync>),
}

impl FileStore {
    pub(crate) fn new(
        backend: Arc<dyn FileStoreBackend>,
        access: StoreAccess,
        deadline: Instant,
        cancellation: CancellationToken,
    ) -> (Self, WriteHold) {
        let writes_open = Arc::new(AtomicBool::new(true));

        (
            Self {
                backend,
                access,
                deadline,
                cancellation,
                writes_open: Arc::clone(&writes_open),
            },
            WriteHold(writes_open),
        )
    }

    /// Runs `operation` under the store's lease, so a read-modify-write
    /// sees only what it read itself. The operation is synchronous and does
    /// disk work, so a hook runs it on a blocking thread.
    pub fn with_lease<T>(
        &self,
        operation: impl FnOnce(&mut LeasedStore<'_>) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        self.check_open()?;

        // The store waits on the real clock, so it is given what remains of
        // the hook's budget, not the deadline as an instant: under a test's
        // paused clock, which the real one runs ahead of, that instant may
        // lie in the real past before the hook has begun.
        let remaining = self.deadline.saturating_duration_since(Instant::now());
        let files = self.backend.lease(std::time::Instant::now() + remaining)?;

        operation(&mut LeasedStore { files, store: self })
    }

    fn check_open(&self) -> Result<(), StoreError> {
        if self.cancellation.is_cancelled() {
            Err(StoreError::Cancelled)
        } else {
            Ok(())
        }
    }

    fn check_writable(&self) -> Result<(), StoreError> {
        self.check_open()?;

        if self.access == StoreAccess::ReadOnly {
            Err(StoreError::ReadOnly)
        } else if self.writes_open.load(Ordering::SeqCst) {
            Ok(())
        } else {
            Err(StoreError::WritesRevoked)
        }
    }
}

/// The store while a hook holds its lease.
#[derive(Debug)]
pub struct LeasedStore<'a> {
    files: Box<dyn LeasedFiles + 'a>,
    store: &'a FileStore,
}

impl LeasedStore<'_> {
    /// A document, or `None` when there is none at `path`.
    pub fn read_json(&self, path: &str) -> Result<Option<Value>, StoreError> {
        self.store.check_open()?;
        self.files.read_json(path)
    }

    pub fn read_jsonl(&self, path: &str) -> Result<Vec<Value>, StoreError> {
        self.store.check_open()?;
        self.files.read_jsonl(path)
    }

    /// A text file, or `None` when there is none at `path`.
    pub fn read_text(&self, path: &str) -> Result<Option<String>, StoreError> {
        self.store.check_open()?;
        self.files.read_text(path)
    }

    pub fn write_json(&mut self, path: &str, value: &Value) -> Result<(), StoreError> {
        self.store.check_writable()?;
        self.files.write_json(path, value)
    }

    pub fn append_jsonl(&mut self, path: &str, value: &Value) -> Result<(), StoreError> {
        self.store.check_writable()?;
        self.files.append_jsonl(path, value)
    }

    pub fn write_text(&mut self, path: &str, text: &str) -> Result<(), StoreError> {
        self.store.check_writable()?;
        self.files.write_text(path, text)
    }

    pub fn remove(&mut self, path: &str) -> Result<(), StoreError> {
        self.store.check_writable()?;
        self.files.remove(path)
    }
}

/// The store a hook holds, for whatever takes leased files, each call
/// checked as the hook's own calls are.
impl LeasedFiles for LeasedStore<'_> {
    fn read_json(&self, path: &str) -> Result<Option<Value>, StoreError> {
        LeasedStore::read_json(self, path)
    }

    fn read_jsonl(&self, path: &str) -> Result<Vec<Value>, StoreError> {
        LeasedStore::read_jsonl(self, path)
    }

    fn read_text(&self, path: &str) -> Result<Option<String>, StoreError> {
        LeasedStore::read_text(self, path)
    }

    fn write_json(&mut self, path: &str, value: &Value) -> Result<(), StoreError> {
        LeasedStore::write_json(self, path, value)
    }

    fn append_jsonl(&mut self, path: &str, value: &Value) -> Result<(), StoreError> {
        LeasedStore::append_jsonl(self, path, value)
    }

    fn write_text(&mut self, path: &str, text: &str) -> Result<(), StoreError> {
        LeasedStore::write_text(self, path, text)
    }

    fn remove(&mut self, path: &str) -> Result<(), StoreError> {
        LeasedStore::remove(self, path)
    }
}

#[cfg(any(test, feature = "fake"))]
pub use fake::{MemoryFiles, MemoryStore};

/// The store kept in memory for tests, without its rules.
#[cfg(any(test, feature = "fake"))]
mod fake {
    use std::collections::BTreeMap;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Mutex, MutexGuard, PoisonError};

    use serde_json::Value;

    use super::{FileStoreBackend, LeasedFiles, StoreError};

    #[derive(Debug, Default)]
    pub struct MemoryFiles {
        pub documents: BTreeMap<String, Value>,
        pub logs: BTreeMap<String, Vec<Value>>,
        pub texts: BTreeMap<String, String>,
        pub writes: usize,
        pub unwritable: Option<&'static str>,
    }

    impl LeasedFiles for MemoryFiles {
        fn read_json(&self, path: &str) -> Result<Option<Value>, StoreError> {
            Ok(self.documents.get(path).cloned())
        }

        fn read_jsonl(&self, path: &str) -> Result<Vec<Value>, StoreError> {
            Ok(self.logs.get(path).cloned().unwrap_or_default())
        }

        fn read_text(&self, path: &str) -> Result<Option<String>, StoreError> {
            Ok(self.texts.get(path).cloned())
        }

        fn write_json(&mut self, path: &str, value: &Value) -> Result<(), StoreError> {
            if self.unwritable == Some(path) {
                return Err(StoreError::Store("the disk is full".into()));
            }

            self.documents.insert(path.to_owned(), value.clone());
            self.writes += 1;
            Ok(())
        }

        fn append_jsonl(&mut self, path: &str, value: &Value) -> Result<(), StoreError> {
            self.logs
                .entry(path.to_owned())
                .or_default()
                .push(value.clone());
            self.writes += 1;
            Ok(())
        }

        fn write_text(&mut self, path: &str, text: &str) -> Result<(), StoreError> {
            self.texts.insert(path.to_owned(), text.to_owned());
            self.writes += 1;
            Ok(())
        }

        fn remove(&mut self, path: &str) -> Result<(), StoreError> {
            self.documents.remove(path);
            self.texts.remove(path);
            self.writes += 1;
            Ok(())
        }
    }

    #[derive(Debug, Default)]
    pub struct MemoryStore {
        files: Mutex<MemoryFiles>,
        leases: AtomicUsize,
        waited_until: Mutex<Option<std::time::Instant>>,
    }

    impl MemoryStore {
        fn files(&self) -> MutexGuard<'_, MemoryFiles> {
            self.files.lock().unwrap_or_else(PoisonError::into_inner)
        }

        #[must_use]
        pub fn leases(&self) -> usize {
            self.leases.load(Ordering::SeqCst)
        }

        #[must_use]
        pub fn waited_until(&self) -> Option<std::time::Instant> {
            *self
                .waited_until
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
        }
    }

    impl FileStoreBackend for MemoryStore {
        fn lease(
            &self,
            deadline: std::time::Instant,
        ) -> Result<Box<dyn LeasedFiles + '_>, StoreError> {
            self.leases.fetch_add(1, Ordering::SeqCst);
            *self
                .waited_until
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(deadline);
            Ok(Box::new(self.files()))
        }
    }

    impl LeasedFiles for MutexGuard<'_, MemoryFiles> {
        fn read_json(&self, path: &str) -> Result<Option<Value>, StoreError> {
            (**self).read_json(path)
        }

        fn read_jsonl(&self, path: &str) -> Result<Vec<Value>, StoreError> {
            (**self).read_jsonl(path)
        }

        fn read_text(&self, path: &str) -> Result<Option<String>, StoreError> {
            (**self).read_text(path)
        }

        fn write_json(&mut self, path: &str, value: &Value) -> Result<(), StoreError> {
            (**self).write_json(path, value)
        }

        fn append_jsonl(&mut self, path: &str, value: &Value) -> Result<(), StoreError> {
            (**self).append_jsonl(path, value)
        }

        fn write_text(&mut self, path: &str, text: &str) -> Result<(), StoreError> {
            (**self).write_text(path, text)
        }

        fn remove(&mut self, path: &str) -> Result<(), StoreError> {
            (**self).remove(path)
        }
    }
}
