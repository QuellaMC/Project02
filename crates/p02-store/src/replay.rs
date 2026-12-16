//! The replay: a session's log read back into its records. A record
//! belongs to the turn its event started, or opens the session as its
//! continuation; one that belongs nowhere does not fit, so a read skips it
//! and an append refuses it.

use std::collections::HashSet;

use p02_contracts::ConversationTurn;
use p02_core::{EventId, EventIdentity, TraceId};

use crate::history::{ConversationHistory, project};
use crate::jsonl::SkippedLines;
use crate::record::{LogRecord, RecordBody};

/// A session as its log has it: the records that fit, in order, and the
/// lines the read skipped.
#[derive(Clone, Debug, Default)]
pub struct SessionReplay {
    records: Vec<LogRecord>,
    /// The turns the log started, by the identity of each one's event.
    turns: HashSet<(EventId, TraceId)>,
    skipped_lines: SkippedLines,
}

/// Why a record does not fit the records before it.
#[derive(Debug, thiserror::Error)]
pub enum ReplayError {
    #[error("event \"{0}\" started no turn of the session, so no record of it belongs to one")]
    NotStarted(EventId),
}

impl SessionReplay {
    #[must_use]
    pub fn records(&self) -> &[LogRecord] {
        &self.records
    }

    /// The turns the model replays, and the summary a continued session
    /// opens with: the one projection of the log, whether the session is
    /// running now or was read back.
    #[must_use]
    pub fn history(&self) -> ConversationHistory {
        project(&self.records)
    }

    /// The turn of event `event` as the model replays it, projected from
    /// its records alone; none until it is a turn of the history, as
    /// [`SessionReplay::history`] has it.
    #[must_use]
    pub fn turn(&self, event: &EventIdentity) -> Option<ConversationTurn> {
        project(
            self.records
                .iter()
                .filter(|record| record.identity() == event),
        )
        .turns
        .pop()
    }

    /// The committed lines of the log its read skipped: each was no
    /// record, or a record that did not fit.
    #[must_use]
    pub fn skipped_lines(&self) -> &SkippedLines {
        &self.skipped_lines
    }

    /// Takes committed line `line` of the log, `bytes`, in, or skips it:
    /// whether it was taken.
    pub(crate) fn read_line(&mut self, line: usize, bytes: &[u8]) -> bool {
        let taken = LogRecord::from_line(bytes).is_ok_and(|record| self.apply(record).is_ok());

        if !taken {
            self.skipped_lines.push(line);
        }

        taken
    }

    /// Takes `record` in after the records before it, or refuses it and
    /// changes nothing.
    pub(crate) fn apply(&mut self, record: LogRecord) -> Result<(), ReplayError> {
        let key = key_of(record.identity());

        match record.body() {
            RecordBody::EventReceived(_) => {
                self.turns.insert(key);
            }
            RecordBody::SessionContinued(_) if self.records.is_empty() => {}
            _ if !self.turns.contains(&key) => {
                return Err(ReplayError::NotStarted(
                    record.identity().event_id().clone(),
                ));
            }
            _ => {}
        }

        self.records.push(record);
        Ok(())
    }
}

fn key_of(identity: &EventIdentity) -> (EventId, TraceId) {
    (identity.event_id().clone(), identity.trace_id().clone())
}
