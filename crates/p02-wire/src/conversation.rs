use p02_core::{
    ClientStamp, ConversationId, Member, MessageId, SpeakerName, Timestamp, VisibleMessageRole,
    VisibleText,
};
use p02_shared::{Identifier, vocabulary};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::text::{Short, Text};

/// The character whose chat with the person to open.
#[derive(Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OpenConversationBody {
    pub character_id: Short,
}

/// What came of opening a character's chat with the person.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "status",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum OpenOutcome {
    Opened {
        conversation_id: ConversationId,
        character_id: Identifier,
    },
    Refused {
        reason: OpenRefusal,
        message: String,
    },
    Failed(StorageFailure),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum OpenRefusal {
    CharacterUnavailable,
}

/// The person's line into one conversation, with the two stamps its client
/// puts on it: which surface carried it, and the id a repeat of the same
/// submission reuses.
#[derive(Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GatewayMessage {
    pub conversation_id: Short,
    pub text: Text,
    pub source: ClientStamp,
    pub client_message_id: ClientStamp,
}

/// What became of a line posted to a character: in her chat, where her
/// phone rings with it and the stream tells how her turn on it ended, or
/// refused at once.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "status",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum SubmitOutcome {
    /// In her chat now, after every message before it.
    Posted { message_id: MessageId },
    /// In her chat already, under the same id.
    AlreadyPosted { message_id: MessageId },
    /// Refused before it was posted.
    Refused {
        reason: TurnRefusal,
        message: String,
    },
    /// Her chat could not take it.
    Failed(StorageFailure),
}

vocabulary! {
    /// Why a line was refused before it was posted.
    #[ts(rename = "GatewayRefusalReason")]
    #[schemars(rename = "GatewayRefusalReason")]
    TurnRefusal {
        UnknownConversation = "unknown_conversation",
        CharacterUnavailable = "character_unavailable",
        LineNotTranslated = "line_not_translated",
    }
}

/// An ordinary failure of the home's storage, a full disk, a permission or
/// a damaged record, which the person is told and which is no bug.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
pub struct StorageFailure {
    pub code: String,
    pub message: String,
}

/// One page of a conversation's scrollback, chronological within the page;
/// `earlier` is the cursor of the page before it, while older messages
/// exist.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(
    tag = "status",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
#[ts(optional_fields)]
pub enum HistoryOutcome {
    Ok {
        conversation_id: ConversationId,
        character_id: Identifier,
        messages: Vec<ChatMessage>,
        #[serde(skip_serializing_if = "Option::is_none")]
        earlier: Option<String>,
    },
    Refused {
        reason: HistoryRefusal,
        message: String,
    },
    Failed(StorageFailure),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum HistoryRefusal {
    UnknownConversation,
    InvalidPage,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
pub struct ChatMessage {
    pub message_id: MessageId,
    pub role: VisibleMessageRole,
    pub speaker_id: Identifier,
    pub speaker_name: SpeakerName,
    /// The message as she read it or wrote it.
    pub text: VisibleText,
    /// The person's line as they wrote it, when she read it in her own
    /// language.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub written: Option<VisibleText>,
    /// Her message in the person's language, when she speaks another.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translation: Option<VisibleText>,
    pub sent_at: Timestamp,
    /// When the other member read it: she the person's line, as her turn
    /// took it, and the person hers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read_at: Option<Timestamp>,
    /// The id of the app the person's line came in, or hers went in, as
    /// `messages` or `telegram`.
    pub app: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<ClientStamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_message_id: Option<ClientStamp>,
}

/// `unread` counts the messages from its other members past the person's
/// read mark, and `notifications` is false while the person has muted it.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
pub struct ChatSummary {
    pub conversation_id: ConversationId,
    pub members: Vec<Member>,
    pub unread: u32,
    pub notifications: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub newest: Option<ChatMessage>,
}

/// The message of hers in a conversation that the person read: the newest
/// the chat showed them.
#[derive(Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReadBody {
    pub message_id: Short,
}

/// What came of the person reading a message of hers: kept in their chat,
/// whose read her phone's Messages shows; or why it is not.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(
    tag = "status",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum ReadOutcome {
    Ok,
    Refused {
        reason: ReadRefusal,
        message: String,
    },
    /// The chat could not be written.
    Failed {
        message: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum ReadRefusal {
    UnknownConversation,
    /// The conversation holds no message of hers by that id.
    UnknownMessage,
}

/// The person's switch for a chat's notifications: off, it is muted.
#[derive(Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct NotificationsBody {
    pub on: bool,
}

/// What came of the person turning a chat's notifications on or off: kept,
/// with the chat as it now stands; or why it is not.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(
    tag = "status",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum NotificationsOutcome {
    Ok {
        chat: Box<ChatSummary>,
    },
    Refused {
        reason: NotificationsRefusal,
        message: String,
    },
    /// The chat could not be written.
    Failed {
        message: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum NotificationsRefusal {
    UnknownConversation,
}
