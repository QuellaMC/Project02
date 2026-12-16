//! A chat as one scrollback: a page is filled backward from its newest
//! message, chronological within it, and its cursor is the number of the
//! oldest message it holds, before which the page further back ends; and
//! the newest messages of one app, as her phone shows them. Every message
//! says when the other member read it.

use std::num::NonZeroU64;

use p02_core::{Conversation, Member, MessageId};
use p02_shared::Identifier;
use p02_store::{ChatState, StoredMessage};
use p02_wire::{ChatMessage, HistoryOutcome, HistoryRefusal};

const DEFAULT_LIMIT: usize = 100;
const MAX_LIMIT: usize = 500;
const INVALID_PAGE: &str = "A history page takes a number as its limit and, to read further \
     back, the cursor the previous page returned.";

/// Which page of a scrollback to read, as a client asks for it: the
/// cursor a previous page returned, for older messages than it held, and
/// how many messages, 100 unless given, held to 1 to 500.
#[derive(Clone, Debug, Default)]
pub struct HistoryPage {
    pub before: Option<String>,
    pub limit: Option<String>,
}

/// The page `asked` of `chat`, the person's with `character`, as its log
/// `state` holds it: refused for a cursor no page hands out.
pub(crate) fn page(
    chat: &Conversation,
    character: Identifier,
    state: &ChatState,
    asked: &HistoryPage,
) -> HistoryOutcome {
    let messages = state.messages();
    let Some((limit, end)) = read(asked, messages.len()) else {
        return HistoryOutcome::Refused {
            reason: HistoryRefusal::InvalidPage,
            message: INVALID_PAGE.to_owned(),
        };
    };
    let start = end.saturating_sub(limit);

    HistoryOutcome::Ok {
        conversation_id: chat.id().clone(),
        character_id: character,
        messages: messages[start..end]
            .iter()
            .map(|message| shown(chat, state, message))
            .collect(),
        earlier: (start > 0).then(|| messages[start].n.to_string()),
    }
}

/// The newest messages of `chat` that are `wanted`, `count` at most,
/// oldest first, as its log `state` holds them.
pub(crate) fn newest(
    chat: &Conversation,
    state: &ChatState,
    wanted: impl Fn(&ChatMessage) -> bool,
    count: usize,
) -> Vec<ChatMessage> {
    let mut newest: Vec<ChatMessage> = state
        .messages()
        .iter()
        .rev()
        .map(|message| shown(chat, state, message))
        .filter(|message| wanted(message))
        .take(count)
        .collect();

    newest.reverse();
    newest
}

/// The one reading of a page request, of a chat of `held` messages: how
/// many messages, and where the page ends, one past its newest; none for a
/// cursor no page hands out.
fn read(asked: &HistoryPage, held: usize) -> Option<(usize, usize)> {
    let limit = match &asked.limit {
        None => DEFAULT_LIMIT,
        Some(text) => text.parse::<usize>().ok()?.clamp(1, MAX_LIMIT),
    };
    let end = match &asked.before {
        None => held,
        Some(cursor) => usize::try_from(cursor.parse::<NonZeroU64>().ok()?.get() - 1)
            .ok()
            .filter(|end| *end <= held)?,
    };

    Some((limit, end))
}

pub(crate) fn shown(
    chat: &Conversation,
    state: &ChatState,
    message: &StoredMessage,
) -> ChatMessage {
    let other = chat
        .members()
        .iter()
        .find(|member| **member != message.from);
    let hers = chat
        .character()
        .and_then(|her| message.form(&Member::character(her.clone())));

    ChatMessage {
        message_id: MessageId::new(chat.id().clone(), message.n),
        role: message.from.kind,
        speaker_id: message.from.id.clone(),
        speaker_name: message.name.clone(),
        text: hers.unwrap_or(&message.text).clone(),
        written: hers.map(|_| message.text.clone()),
        translation: message.form(&Member::local_user()).cloned(),
        sent_at: message.at.clone(),
        read_at: other
            .and_then(|other| state.read_at(other, message.n))
            .cloned(),
        app: message.app.clone(),
        source: message.source.clone(),
        client_message_id: message.client_message_id.clone(),
    }
}
