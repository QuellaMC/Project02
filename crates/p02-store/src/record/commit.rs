use std::num::NonZeroU32;

use p02_contracts::Evidence;
use p02_core::{ClientStamp, VisibleMessage, VisibleMessageRole, app_of};
use serde::{Deserialize, Serialize};

/// A visible message committed: the person's line, stamped by the client
/// that carried it, or a character's reply, named by the round that said
/// it, with the app it went in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "WireCommit", into = "WireCommit")]
pub struct MessageCommitted {
    message: VisibleMessage,
    said: Said,
}

#[derive(Clone, Debug, PartialEq)]
enum Said {
    ByPerson {
        source: ClientStamp,
        client_message_id: ClientStamp,
    },
    ByCharacter {
        round: NonZeroU32,
        app: String,
        evidence: Vec<Evidence>,
    },
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireCommit {
    visible_message: VisibleMessage,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source: Option<ClientStamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    client_message_id: Option<ClientStamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    app: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    round: Option<NonZeroU32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    runtime_plugin_evidence: Vec<Evidence>,
}

impl MessageCommitted {
    /// The person's line, `message`, as she read it, carried by the surface
    /// `source` and submitted by its client under `client_message_id`.
    #[must_use]
    pub fn user(
        message: VisibleMessage,
        source: ClientStamp,
        client_message_id: ClientStamp,
    ) -> Self {
        Self {
            message,
            said: Said::ByPerson {
                source,
                client_message_id,
            },
        }
    }

    /// A character's reply, `message`, said in round `round` and sent in the
    /// app `app`, with the evidence that came with it.
    #[must_use]
    pub fn character(
        message: VisibleMessage,
        round: NonZeroU32,
        app: String,
        evidence: Vec<Evidence>,
    ) -> Self {
        Self {
            message,
            said: Said::ByCharacter {
                round,
                app,
                evidence,
            },
        }
    }

    /// The message as the character was given it or wrote it.
    #[must_use]
    pub fn message(&self) -> &VisibleMessage {
        &self.message
    }

    /// The round that said a character's reply; none for the person's line.
    #[must_use]
    pub fn round(&self) -> Option<NonZeroU32> {
        match &self.said {
            Said::ByCharacter { round, .. } => Some(*round),
            Said::ByPerson { .. } => None,
        }
    }

    /// The id of the app the message is in: the one a character's reply
    /// went in, or the one the person's line came in, as its stamp tells.
    #[must_use]
    pub fn app(&self) -> &str {
        match &self.said {
            Said::ByCharacter { app, .. } => app,
            Said::ByPerson { source, .. } => app_of(Some(source)),
        }
    }

    /// The stamp of the surface the person's line came from; none for a
    /// reply.
    #[must_use]
    pub fn source(&self) -> Option<&ClientStamp> {
        match &self.said {
            Said::ByPerson { source, .. } => Some(source),
            Said::ByCharacter { .. } => None,
        }
    }

    /// The id the person's client submitted the line under; none for a
    /// reply.
    #[must_use]
    pub fn client_message_id(&self) -> Option<&ClientStamp> {
        match &self.said {
            Said::ByPerson {
                client_message_id, ..
            } => Some(client_message_id),
            Said::ByCharacter { .. } => None,
        }
    }
}

impl TryFrom<WireCommit> for MessageCommitted {
    type Error = &'static str;

    fn try_from(wire: WireCommit) -> Result<Self, Self::Error> {
        let said = match wire.visible_message.role {
            VisibleMessageRole::User => match (wire.source, wire.client_message_id) {
                (Some(source), Some(client_message_id)) => Said::ByPerson {
                    source,
                    client_message_id,
                },
                _ => return Err("the person's line carries the stamps its client put on it"),
            },
            VisibleMessageRole::Character => match (wire.round, wire.app) {
                (Some(round), Some(app)) => Said::ByCharacter {
                    round,
                    app,
                    evidence: wire.runtime_plugin_evidence,
                },
                _ => return Err("a character's reply names the round that said it and its app"),
            },
        };

        Ok(Self {
            message: wire.visible_message,
            said,
        })
    }
}

impl From<MessageCommitted> for WireCommit {
    fn from(commit: MessageCommitted) -> Self {
        match commit.said {
            Said::ByPerson {
                source,
                client_message_id,
            } => Self {
                visible_message: commit.message,
                source: Some(source),
                client_message_id: Some(client_message_id),
                app: None,
                round: None,
                runtime_plugin_evidence: Vec::new(),
            },
            Said::ByCharacter {
                round,
                app,
                evidence,
            } => Self {
                visible_message: commit.message,
                source: None,
                client_message_id: None,
                app: Some(app),
                round: Some(round),
                runtime_plugin_evidence: evidence,
            },
        }
    }
}
