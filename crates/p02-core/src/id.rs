use std::fmt;
use std::num::NonZeroU64;

use p02_shared::Identifier;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// A conversation: an ASCII letter or digit, then up to 55 ASCII letters,
/// digits, `_` or `-`.
#[derive(
    Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema, TS,
)]
#[serde(try_from = "String")]
pub struct ConversationId(String);

/// Why a text is not a [`ConversationId`].
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error(
    "not a conversation id: an ASCII letter or digit, then up to 55 ASCII letters, digits, '_' \
     or '-'"
)]
pub struct ParseConversationIdError;

impl ConversationId {
    const MAX_LEN: usize = 56;

    /// A new conversation's id, `conv_` and a random UUID: the one way an
    /// id is minted.
    #[must_use]
    pub fn mint() -> Self {
        Self(format!("conv_{}", Uuid::new_v4()))
    }

    /// # Errors
    ///
    /// [`ParseConversationIdError`] when `value` is not in the pattern.
    pub fn new(value: &str) -> Result<Self, ParseConversationIdError> {
        let mut bytes = value.bytes();
        let in_pattern = value.len() <= Self::MAX_LEN
            && bytes
                .next()
                .is_some_and(|byte| byte.is_ascii_alphanumeric())
            && bytes.all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte));

        if in_pattern {
            Ok(Self(value.to_owned()))
        } else {
            Err(ParseConversationIdError)
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ConversationId {
    type Error = ParseConversationIdError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(&value)
    }
}

impl fmt::Display for ConversationId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// A session: one segment of a character's turn log, `<character id>.<n>`.
/// Her first session is 1, and a session continued when its context fills
/// is the next. Sessions order by character, then by segment number.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct SessionId {
    character: Identifier,
    segment: NonZeroU64,
}

/// Why a text is not a [`SessionId`].
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error(
    "not a session id: a character id, then '.' and a segment number from 1 without leading zeros"
)]
pub struct ParseSessionIdError;

impl SessionId {
    #[must_use]
    pub fn new(character: Identifier, segment: NonZeroU64) -> Self {
        Self { character, segment }
    }

    /// # Errors
    ///
    /// [`ParseSessionIdError`] when `value` is not a character id and a
    /// segment number joined by `.`, the last one, since a character id may
    /// hold a dot.
    pub fn parse(value: &str) -> Result<Self, ParseSessionIdError> {
        let (character, digits) = value.rsplit_once('.').ok_or(ParseSessionIdError)?;
        let segment = counting_number(digits).ok_or(ParseSessionIdError)?;
        let character = Identifier::new(character).map_err(|_| ParseSessionIdError)?;

        Ok(Self::new(character, segment))
    }

    #[must_use]
    pub fn character(&self) -> &Identifier {
        &self.character
    }

    #[must_use]
    pub fn segment(&self) -> NonZeroU64 {
        self.segment
    }
}

impl TryFrom<String> for SessionId {
    type Error = ParseSessionIdError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}

impl From<SessionId> for String {
    fn from(id: SessionId) -> Self {
        id.to_string()
    }
}

impl fmt::Display for SessionId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}", self.character, self.segment)
    }
}

/// A message's place in its chat: `<conversation id>:message-<n>`,
/// numbered from 1, one more than the message before it. Messages order by
/// chat, then by number: a chat's, as they were posted.
#[derive(
    Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema, TS,
)]
#[serde(try_from = "String", into = "String")]
#[ts(as = "String")]
pub struct MessageId {
    conversation_id: ConversationId,
    number: NonZeroU64,
}

/// Why a text is not a [`MessageId`].
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error(
    "not a message id: a conversation id, then ':message-' and a number from 1 without leading \
     zeros"
)]
pub struct ParseMessageIdError;

impl MessageId {
    const INFIX: &str = ":message-";

    #[must_use]
    pub fn new(conversation_id: ConversationId, number: NonZeroU64) -> Self {
        Self {
            conversation_id,
            number,
        }
    }

    /// # Errors
    ///
    /// [`ParseMessageIdError`] when `value` is not a conversation id and a
    /// message number joined by `:message-`.
    pub fn parse(value: &str) -> Result<Self, ParseMessageIdError> {
        let (conversation, digits) = value.rsplit_once(Self::INFIX).ok_or(ParseMessageIdError)?;
        let number = counting_number(digits).ok_or(ParseMessageIdError)?;
        let conversation_id = ConversationId::new(conversation).map_err(|_| ParseMessageIdError)?;

        Ok(Self {
            conversation_id,
            number,
        })
    }

    #[must_use]
    pub fn conversation_id(&self) -> &ConversationId {
        &self.conversation_id
    }

    #[must_use]
    pub fn number(&self) -> NonZeroU64 {
        self.number
    }
}

impl TryFrom<String> for MessageId {
    type Error = ParseMessageIdError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}

impl From<MessageId> for String {
    fn from(id: MessageId) -> Self {
        id.to_string()
    }
}

impl fmt::Display for MessageId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}{}{}",
            self.conversation_id,
            Self::INFIX,
            self.number
        )
    }
}

/// A number from 1, written without leading zeros.
fn counting_number(digits: &str) -> Option<NonZeroU64> {
    if digits.starts_with('0') || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }

    digits.parse().ok()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn session(text: &str) -> SessionId {
        SessionId::parse(text).unwrap()
    }

    #[test]
    fn a_conversation_id_is_accepted_only_in_its_pattern() {
        let longest = format!("c{}", "1".repeat(55));
        let too_long = format!("{longest}2");

        for (text, accepted) in [
            ("conv_6f1c2b9e-77d0-4c43-9b8e-2f0f5d5a1e10", true),
            ("7_x-Y", true),
            (longest.as_str(), true),
            ("", false),
            ("_conv", false),
            ("conv.1", false),
            ("conv 1", false),
            ("conv:1", false),
            (too_long.as_str(), false),
        ] {
            assert_eq!(ConversationId::new(text).is_ok(), accepted, "{text}");
        }
    }

    #[test]
    fn a_minted_conversation_id_is_a_new_id_in_its_pattern() {
        let minted = ConversationId::mint();

        assert_eq!(ConversationId::new(minted.as_str()), Ok(minted.clone()));
        assert!(minted.as_str().starts_with("conv_"), "{minted}");
        assert_ne!(minted, ConversationId::mint());
    }

    #[test]
    fn a_session_id_names_its_character_and_its_segment() {
        let id = session("mira.12");

        assert_eq!(id.character().as_str(), "mira");
        assert_eq!(id.segment().get(), 12);
        assert_eq!(serde_json::to_value(&id).unwrap(), json!("mira.12"));
        assert_eq!(
            SessionId::new(Identifier::new("mira.v2").unwrap(), NonZeroU64::MIN).to_string(),
            "mira.v2.1"
        );
        assert_eq!(session("mira.v2.3").character().as_str(), "mira.v2");

        for text in [
            "mira",
            "mira.",
            "mira.0",
            "mira.01",
            "mira.1x",
            ".1",
            "2b.1",
            "mi ra.1",
            "mira.99999999999999999999",
        ] {
            assert_eq!(SessionId::parse(text), Err(ParseSessionIdError), "{text}");
            assert!(
                serde_json::from_value::<SessionId>(json!(text)).is_err(),
                "{text}"
            );
        }
    }

    #[test]
    fn sessions_order_by_character_then_by_segment_number() {
        let mut sessions = vec![session("wren.1"), session("mira.10"), session("mira.9")];

        sessions.sort();

        assert_eq!(
            sessions,
            [session("mira.9"), session("mira.10"), session("wren.1")]
        );
    }

    #[test]
    fn a_message_id_names_its_chat_and_its_number() {
        let id = MessageId::parse("conv_1:message-14").unwrap();

        assert_eq!(id.conversation_id().as_str(), "conv_1");
        assert_eq!(id.number().get(), 14);
        assert_eq!(
            serde_json::to_value(&id).unwrap(),
            json!("conv_1:message-14")
        );
        assert_eq!(
            MessageId::new(ConversationId::new("c").unwrap(), NonZeroU64::MIN).to_string(),
            "c:message-1"
        );

        for text in [
            "conv_1:message-0",
            "conv_1:message-07",
            "conv_1:message-",
            "conv_1:message-1x",
            "conv_1-message-1",
            ":message-1",
            "conv.1:message-1",
            "conv_1:message-99999999999999999999",
        ] {
            assert_eq!(MessageId::parse(text), Err(ParseMessageIdError), "{text}");
        }
    }
}
