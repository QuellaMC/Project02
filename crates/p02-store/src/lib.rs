#![forbid(unsafe_code)]

mod character_data;
mod chatgpt;
mod chats;
mod daemon;
mod database;
mod digest;
mod error;
mod feed;
mod history;
mod home;
mod jsonl;
mod layout;
mod lock;
mod log;
mod marker;
mod packages;
mod plugin_files;
mod record;
mod replay;
mod sessions;
mod storage;
#[cfg(test)]
mod test_process;

pub use character_data::CharacterData;
pub use chatgpt::ChatgptTokens;
pub use chats::{
    ChatCatalog, ChatState, ChatView, ChatWriter, Form, LeftOutChat, NewMessage, StoredMessage,
};
pub use daemon::DaemonLease;
pub use database::OpenDatabaseError;
pub use error::{BusyCode, StorageError};
pub use history::ConversationHistory;
pub use home::{Home, SettingsDocument};
pub use jsonl::SkippedLines;
pub use layout::EntryKind;
pub use lock::Lease;
pub use log::{SessionLog, SessionWriter};
pub use marker::{MarkerProblem, Scope};
pub use packages::HeldPackage;
pub use plugin_files::{FileKind, ValueProblem};
pub use record::{
    AfterTurnCommitted, ContinuedFrom, EventReceived, Judgement, LogRecord, MessageCommitted,
    RecordBody, RecordError, RecordKind, RoundRecord, RuntimeRejection, SessionContinuation,
    SessionContinued, Summarizer, SummaryProvider, ToolCallFinished, ToolCallStarted,
    TurnCompleted, TurnRejected, TurnRejection, TurnStatus,
};
pub use replay::{ReplayError, SessionReplay};
pub use sessions::{SessionCatalog, SessionEntry};
