use p02_shared::Identifier;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::event::Timestamp;
use crate::id::ConversationId;
use crate::message::{LOCAL_USER, VisibleMessageRole};

/// A member of a chat, the person or a character, by kind and id: a name is
/// no part of a chat, since each message carries its sender's. Members
/// order by kind, characters first, then by id.
#[derive(
    Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema, TS,
)]
pub struct Member {
    pub kind: VisibleMessageRole,
    pub id: Identifier,
}

impl Member {
    /// The name the person goes by until they choose one: what the settings
    /// default to, and what the prompt reads as no name at all.
    pub const DEFAULT_LOCAL_USER_NAME: &'static str = "You";

    /// The person's speaker id, `local-user` in every conversation.
    #[must_use]
    pub fn local_user_id() -> &'static Identifier {
        &LOCAL_USER
    }

    /// The person, who is the speaker `local-user` in every conversation.
    #[must_use]
    pub fn local_user() -> Self {
        Self {
            kind: VisibleMessageRole::User,
            id: LOCAL_USER.clone(),
        }
    }

    #[must_use]
    pub fn character(id: Identifier) -> Self {
        Self {
            kind: VisibleMessageRole::Character,
            id,
        }
    }

    /// Whether this is the person, whoever else is in the chat.
    #[must_use]
    pub fn is_local_user(&self) -> bool {
        self.kind == VisibleMessageRole::User && self.id == *LOCAL_USER
    }
}

/// One chat between a set of members. A direct chat is the two-member
/// case; a group, or characters among themselves, is the same shape with
/// another set.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", try_from = "UncheckedConversation")]
pub struct Conversation {
    id: ConversationId,
    members: Vec<Member>,
    created_at: Timestamp,
}

/// Why members do not make a [`Conversation`].
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ParseConversationError {
    #[error("a chat needs at least two members")]
    TooFewMembers,
    #[error("a chat lists member \"{id}\" twice")]
    RepeatedMember {
        kind: VisibleMessageRole,
        id: Identifier,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UncheckedConversation {
    id: ConversationId,
    members: Vec<Member>,
    created_at: Timestamp,
}

impl Conversation {
    /// A chat between `members`, which it keeps in one order whatever
    /// order they come in.
    ///
    /// # Errors
    ///
    /// [`ParseConversationError`] when there are fewer than two members, or
    /// one is listed twice.
    pub fn new(
        id: ConversationId,
        mut members: Vec<Member>,
        created_at: Timestamp,
    ) -> Result<Self, ParseConversationError> {
        members.sort();

        if members.len() < 2 {
            return Err(ParseConversationError::TooFewMembers);
        }

        if let Some([repeated, _]) = members.array_windows().find(|[left, right]| left == right) {
            return Err(ParseConversationError::RepeatedMember {
                kind: repeated.kind,
                id: repeated.id.clone(),
            });
        }

        Ok(Self {
            id,
            members,
            created_at,
        })
    }

    #[must_use]
    pub fn id(&self) -> &ConversationId {
        &self.id
    }

    #[must_use]
    pub fn members(&self) -> &[Member] {
        &self.members
    }

    #[must_use]
    pub fn created_at(&self) -> &Timestamp {
        &self.created_at
    }

    /// Whether this is the chat between exactly `members`, in whatever
    /// order they come.
    #[must_use]
    pub fn is_between(&self, members: &[Member]) -> bool {
        let mut sorted = members.to_vec();

        sorted.sort();
        self.members == sorted
    }

    /// The character of a direct chat with the person; none for any other
    /// chat.
    #[must_use]
    pub fn character(&self) -> Option<&Identifier> {
        match self.members.as_slice() {
            [her, person]
                if her.kind == VisibleMessageRole::Character && person.is_local_user() =>
            {
                Some(&her.id)
            }
            _ => None,
        }
    }
}

impl TryFrom<UncheckedConversation> for Conversation {
    type Error = ParseConversationError;

    fn try_from(unchecked: UncheckedConversation) -> Result<Self, Self::Error> {
        Self::new(unchecked.id, unchecked.members, unchecked.created_at)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn character(id: &str) -> Member {
        Member::character(Identifier::new(id).unwrap())
    }

    fn conversation(members: Vec<Member>) -> Result<Conversation, ParseConversationError> {
        Conversation::new(
            ConversationId::new("conv_a").unwrap(),
            members,
            Timestamp::new("2026-08-20T00:00:00.000Z").unwrap(),
        )
    }

    fn ids(conversation: &Conversation) -> Vec<&str> {
        conversation
            .members()
            .iter()
            .map(|member| member.id.as_str())
            .collect()
    }

    #[test]
    fn a_chat_keeps_its_members_in_one_order_whatever_order_they_came_in() {
        let user = Member::local_user();
        let mira = character("mira");
        let kai = character("kai");

        let direct = conversation(vec![user.clone(), mira.clone()]).unwrap();

        assert_eq!(ids(&direct), ["mira", "local-user"]);
        assert_eq!(
            conversation(vec![mira.clone(), user.clone()]).unwrap(),
            direct
        );
        assert_eq!(
            ids(&conversation(vec![user, mira.clone(), kai.clone()]).unwrap()),
            ["kai", "mira", "local-user"]
        );
        assert_eq!(
            ids(&conversation(vec![mira, kai]).unwrap()),
            ["kai", "mira"]
        );
    }

    #[test]
    fn a_chat_needs_two_members_each_listed_once() {
        let mira = character("mira");

        assert_eq!(
            conversation(vec![mira.clone()]),
            Err(ParseConversationError::TooFewMembers)
        );
        assert_eq!(
            conversation(vec![mira.clone(), mira.clone()]),
            Err(ParseConversationError::RepeatedMember {
                kind: VisibleMessageRole::Character,
                id: Identifier::new("mira").unwrap(),
            })
        );

        let namesake = Member {
            kind: VisibleMessageRole::User,
            ..mira.clone()
        };

        assert!(conversation(vec![mira, namesake]).is_ok());
    }

    #[test]
    fn a_chat_reads_back_as_it_was_written() {
        let record = json!({
            "id": "conv_a",
            "members": [
                {"kind": "character", "id": "mira"},
                {"kind": "user", "id": "local-user"},
            ],
            "createdAt": "2026-08-20T00:00:00.000Z",
        });
        let parsed: Conversation = serde_json::from_value(record.clone()).unwrap();

        assert_eq!(serde_json::to_value(&parsed).unwrap(), record);

        let mut alone = record;
        alone["members"] = json!([{"kind": "user", "id": "local-user"}]);

        assert!(serde_json::from_value::<Conversation>(alone).is_err());
    }

    #[test]
    fn a_chat_is_between_the_same_members_whatever_their_order() {
        let user = Member::local_user();
        let mira = character("mira");
        let chat = conversation(vec![user.clone(), mira.clone()]).unwrap();

        assert!(chat.is_between(&[mira.clone(), user.clone()]));
        assert!(!chat.is_between(&[user.clone(), character("kai")]));
        assert!(!chat.is_between(&[user.clone(), mira.clone(), character("kai")]));
        assert!(!chat.is_between(&[
            user,
            Member {
                kind: VisibleMessageRole::User,
                ..mira
            }
        ]));
    }
}
