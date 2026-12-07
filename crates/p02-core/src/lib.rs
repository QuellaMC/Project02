#![forbid(unsafe_code)]

mod conversation;
mod event;
mod id;
mod message;
mod selection;
mod session;
mod sleep;

pub use conversation::{Conversation, ParseConversationError, Participant};
pub use event::{
    EventId, EventIdentity, ParseEventIdentityError, ParseIdError, ParseTimestampError, Timestamp,
    TraceId, ago,
};
pub use id::{
    ConversationId, MessageId, ParseConversationIdError, ParseMessageIdError, ParseSessionIdError,
    SessionId,
};
pub use message::{
    AppNames, BlankTextError, CharacterProfile, ClientStamp, LanguageTag, MESSAGES,
    ParseClientStampError, ParseLanguageTagError, ParseSpeakerNameError, ParseVisibleTextError,
    SpeakerName, UserLine, VisibleMessage, VisibleMessageRole, VisibleText, app_of, is_one_line,
};
pub use selection::{SelectCharacterError, select_character};
pub use session::{AppendMessageError, Session};
pub use sleep::{SleepTimes, time_of_day};
