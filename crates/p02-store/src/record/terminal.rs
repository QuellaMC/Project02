use std::num::NonZeroU32;

use p02_contracts::{BEFORE_ROLE_MODEL_CALL_REJECTION, DecisionRejectionReason, Evidence};
use serde::{Deserialize, Serialize};

/// How the work of a turn's plugins ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnStatus {
    Completed,
    CompletedWithFailures,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnCompleted {
    pub round: NonZeroU32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runtime_plugin_evidence: Vec<Evidence>,
}

/// What the plugins did once a completed turn was durable.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AfterTurnCommitted {
    pub status: TurnStatus,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runtime_plugin_evidence: Vec<Evidence>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "WireRejected", into = "WireRejected")]
pub struct TurnRejected {
    rejection: TurnRejection,
    message: String,
    pub runtime_plugin_evidence: Vec<Evidence>,
}

/// Who rejected a turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnRejection {
    /// The runtime, before the model judged anything.
    Runtime(RuntimeRejection),
    /// The verdict on the round the turn ended on.
    Judged {
        round: NonZeroU32,
        reason: DecisionRejectionReason,
    },
}

/// A turn the runtime refused before any round judged it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimeRejection {
    /// A plugin refused the turn before the model was called.
    PluginBeforeRoleModelCallRejected,
    /// The runtime failed before the turn could complete.
    RuntimeFailure,
}

impl RuntimeRejection {
    const ALL: [Self; 2] = [
        Self::PluginBeforeRoleModelCallRejected,
        Self::RuntimeFailure,
    ];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PluginBeforeRoleModelCallRejected => BEFORE_ROLE_MODEL_CALL_REJECTION,
            Self::RuntimeFailure => "runtime_failure",
        }
    }
}

impl TurnRejection {
    /// The reason the record names.
    #[must_use]
    pub fn reason(self) -> &'static str {
        match self {
            Self::Runtime(rejection) => rejection.as_str(),
            Self::Judged { reason, .. } => reason.as_str(),
        }
    }

    /// The round the rejection judged, when it judged one.
    #[must_use]
    pub fn round(self) -> Option<NonZeroU32> {
        match self {
            Self::Runtime(_) => None,
            Self::Judged { round, .. } => Some(round),
        }
    }
}

impl TurnRejected {
    /// A turn rejected as `rejection` says, `message` saying why.
    #[must_use]
    pub fn new(rejection: TurnRejection, message: String) -> Self {
        Self {
            rejection,
            message,
            runtime_plugin_evidence: Vec::new(),
        }
    }

    #[must_use]
    pub fn rejection(&self) -> TurnRejection {
        self.rejection
    }

    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireRejected {
    reason: String,
    message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    round: Option<NonZeroU32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    runtime_plugin_evidence: Vec<Evidence>,
}

impl TryFrom<WireRejected> for TurnRejected {
    type Error = &'static str;

    fn try_from(wire: WireRejected) -> Result<Self, Self::Error> {
        let rejection = match (DecisionRejectionReason::parse(&wire.reason), wire.round) {
            (Some(reason), Some(round)) => TurnRejection::Judged { round, reason },
            (Some(_), None) => return Err("a turn a verdict rejected names the round it judged"),
            (None, _) => TurnRejection::Runtime(
                RuntimeRejection::ALL
                    .into_iter()
                    .find(|rejection| rejection.as_str() == wire.reason)
                    .ok_or("the turn records no reason this build knows")?,
            ),
        };

        Ok(Self {
            rejection,
            message: wire.message,
            runtime_plugin_evidence: wire.runtime_plugin_evidence,
        })
    }
}

impl From<TurnRejected> for WireRejected {
    fn from(rejected: TurnRejected) -> Self {
        Self {
            reason: rejected.rejection.reason().to_owned(),
            message: rejected.message,
            round: rejected.rejection.round(),
            runtime_plugin_evidence: rejected.runtime_plugin_evidence,
        }
    }
}
