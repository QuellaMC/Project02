//! The event stream: what every surface hears, a turn as it runs, and the
//! snapshot a stream that cannot be caught up begins with.

use p02_core::{ClientStamp, ConversationId, Member, MessageId, Timestamp};
use p02_shared::Identifier;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::confirmation::{ConfirmationId, PendingConfirmation, Settlement};
use crate::conversation::{ChatMessage, ChatSummary};
use crate::health::{CharacterState, Health, MaintenanceFailure};
use crate::pairing::{PairingDecision, PairingRequest, PairingSubject};
use crate::protocol::ProtocolVersion;

/// What every surface hears.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
#[ts(rename = "GatewayEvent", optional_fields)]
#[schemars(rename = "GatewayEvent")]
pub enum Event {
    /// Only for a chat the person is in; `notify` asks their desktop to announce it.
    ChatMessage {
        conversation_id: ConversationId,
        message: ChatMessage,
        notify: bool,
    },
    /// The reader read every message up to `messageId`.
    ChatRead {
        conversation_id: ConversationId,
        reader: Member,
        message_id: MessageId,
        read_at: Timestamp,
    },
    /// Follows each `chat_message` and `chat_read`, and each change of the
    /// person's notifications.
    ChatChanged {
        chat: ChatSummary,
    },
    /// Said as a turn begins and whenever it changes, until its completion.
    TurnRunning(RunningTurn),
    /// Carries the stamps of the line that began it, so a surface knows whose turn ended.
    TurnCompleted {
        character_id: Identifier,
        conversation_id: ConversationId,
        /// Absent for a turn of her own, which no line began.
        #[serde(skip_serializing_if = "Option::is_none")]
        source: Option<ClientStamp>,
        #[serde(skip_serializing_if = "Option::is_none")]
        client_message_id: Option<ClientStamp>,
        #[serde(flatten)]
        ending: TurnEnding,
    },
    ConfirmationRequested(PendingConfirmation),
    ConfirmationSettled {
        character_id: Identifier,
        id: ConfirmationId,
        #[serde(flatten)]
        settlement: Settlement,
    },
    PairingRequested(PairingRequest),
    PairingSettled {
        connector_id: Identifier,
        code: String,
        subject: PairingSubject,
        decision: PairingDecision,
    },
    StateChanged {
        character_id: Identifier,
        state: CharacterState,
        #[serde(skip_serializing_if = "Option::is_none")]
        diagnostic: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        maintenance: Option<MaintenanceFailure>,
    },
    /// The daemon's whole state read again: when the settings changed,
    /// before the pass that acts on them, when a connector came onto the
    /// stream or left it, and when the home's sign-in to a ChatGPT plan
    /// changed: a wait began, or ended signed in, failed or called off, or
    /// the person signed out.
    HealthChanged {
        health: Health,
    },
    MaintenanceFailed {
        character_id: Identifier,
        #[serde(flatten)]
        failure: MaintenanceFailure,
    },
    /// Her phone is to be read again: a call of hers to it came back
    /// accepted, a ring's moment of hers began or ended, or the person gave
    /// her an app, removed one or said how one is signed in.
    PhoneChanged {
        character_id: Identifier,
    },
    /// A world is to be read again, named by its id.
    WorldChanged {
        world: Identifier,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum TurnEnding {
    Completed,
    Rejected { reason: String, message: String },
    Failed { message: String },
}

/// A turn as it runs: her character, her thread, the stamps of the line
/// that began it, both or neither, whether she is writing and whether she
/// is using her phone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
pub struct RunningTurn {
    pub character_id: Identifier,
    pub conversation_id: ConversationId,
    /// Absent for a turn of her own, which no line began.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<ClientStamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_message_id: Option<ClientStamp>,
    /// Whether a round of hers is under way: from its request to her model
    /// until its answer is judged and what it said is committed. Never
    /// while her tools run, the plugins prepare or the work after her turn
    /// goes on.
    pub writing: bool,
    /// From a call of hers to her phone that came back accepted until the
    /// end of her next round.
    pub phoning: bool,
}

/// The first frame of a stream that cannot be caught up: the state every
/// later frame moves on from.
#[derive(Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "GatewayReady")]
#[schemars(rename = "GatewayReady")]
pub struct Ready {
    pub protocol_version: ProtocolVersion,
    pub health: Health,
    pub confirmations: Vec<PendingConfirmation>,
    pub pairings: Vec<PairingRequest>,
    pub turns: Vec<RunningTurn>,
    /// In the order they were made.
    pub chats: Vec<ChatSummary>,
}
