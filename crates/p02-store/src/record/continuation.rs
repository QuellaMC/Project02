use std::num::NonZeroU32;

use p02_contracts::{ConversationTurn, RoleModelProvider};
use p02_core::{EventId, SessionId};
use serde::{Deserialize, Serialize};

/// How a session began as the continuation of the one before it: what the
/// earlier conversation amounted to, and its newest turns carried over
/// whole, so the character keeps her footing. Carried turns keep their own
/// identities: they are context here, evidence in the session they came
/// from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionContinuation {
    continued_from: ContinuedFrom,
    summary: String,
    summarized_turn_count: NonZeroU32,
    carried_turns: Vec<ConversationTurn>,
    summarizer: Summarizer,
}

/// The session continued, and the last event it holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContinuedFrom {
    pub session_id: SessionId,
    pub last_event_id: EventId,
}

/// Who wrote the summary: a model, or, without one, the runtime itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Summarizer {
    Model { provider: SummaryProvider },
    Fallback { reason: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SummaryProvider {
    pub name: RoleModelProvider,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

impl SessionContinuation {
    /// A session continuing `continued_from`, the segment before it:
    /// `summary` condenses `summarized_turn_count` turns, and `carried_turns`
    /// follow it whole.
    #[must_use]
    pub fn new(
        continued_from: ContinuedFrom,
        summary: String,
        summarized_turn_count: NonZeroU32,
        carried_turns: Vec<ConversationTurn>,
        summarizer: Summarizer,
    ) -> Self {
        Self {
            continued_from,
            summary,
            summarized_turn_count,
            carried_turns,
            summarizer,
        }
    }

    #[must_use]
    pub fn summary(&self) -> &str {
        &self.summary
    }

    #[must_use]
    pub fn carried_turns(&self) -> &[ConversationTurn] {
        &self.carried_turns
    }
}
