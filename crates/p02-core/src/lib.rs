#![forbid(unsafe_code)]

mod calendar;
mod conversation;
mod event;
mod id;
mod message;
mod selection;
mod sleep;
mod wall_clock;

pub use calendar::{Begins, Calendar};
pub use conversation::{Conversation, Member, ParseConversationError};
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
    SpeakerName, VisibleMessage, VisibleMessageRole, VisibleText, app_of, is_one_line,
};
pub use selection::{SelectCharacterError, select_character};
pub use sleep::{SleepTimes, time_of_day};
pub use wall_clock::{Told, WallClock, where_they_are};
