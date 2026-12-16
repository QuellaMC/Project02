//! The apps she and the person write to each other in: Messages, which
//! every phone comes with, and a connector's app, as Telegram, exactly while
//! it carries her messages, as her phone's caller says. They are the
//! phone's own, written here with no script, since they show what no app is
//! given: the conversation, which her phone's caller reads. Each has one
//! view, the newest messages that went through it, and no action: a message
//! is sent one way only, her `send_message`. Messages shows whether the
//! person read her newest message, as their chat says; Telegram tells
//! nobody whether a message was read.

use std::fmt;

use jiff::civil::DateTime;
use p02_box::Now;
use p02_core::{AppNames, MESSAGES, MessageId, Timestamp, VisibleMessageRole};
use p02_wire::{BubbleFrom, HistoryMessage, Screen, ScreenItem};
use serde_json::json;

use crate::app::App;
use crate::manifest::Manifest;

/// The one view of each, the conversation as it went through it.
const VIEW: &str = "conversation";
/// How many of the newest messages there her screen shows.
const NEWEST: usize = 20;
/// The most of a message a bubble shows, in bytes of UTF-8, so that a
/// screen of twenty keeps well within the JSON limits every answer of her
/// phone is held to.
const BUBBLE_BYTES: usize = 2 * 1_024;
/// Longer than this after the message before it, a message has the day and
/// the time above it.
const PAUSE_MILLIS: i64 = 15 * 60 * 1_000;

const SUMMARY: &str = "Your messages";
const NONE_YET: &str = "No Messages";
const ELLIPSIS: &str = "…";
const DELIVERED: &str = "Delivered";

/// What stands under `hers`, her newest message where her screen shows
/// it, at `now`, after `read`, the newest message of hers the person read
/// and when: `Read` and when, once that is this message or a later one, the
/// time alone on the day it was read and the day otherwise, where the
/// person is in her calendar, as her screen writes them.
fn under(
    (message, at): &(MessageId, Timestamp),
    hers: &HistoryMessage,
    now: &Now,
) -> Option<String> {
    if *message < hers.message_id {
        return None;
    }

    let at = wall(at, now);
    let today = wall(now.at(), now).date();

    Some(format!(
        "Read {}",
        at.strftime(if at.date() == today {
            "%H:%M"
        } else {
            "%A, %B %-d"
        })
    ))
}

/// The conversation between her and the person, as her phone's caller
/// reads it for her phone's own apps.
pub trait Chats: Send + Sync + fmt::Debug {
    /// The apps that carry her messages now, by their ids and names:
    /// Messages, first, then each connector's app that does.
    fn apps(&self) -> AppNames;

    /// The newest messages of the conversation that went through `app`,
    /// `count` at most, oldest first, as the scrollback reads them.
    fn newest(&self, app: &str, count: usize) -> Vec<HistoryMessage>;

    /// The newest message of hers the person read, and when they read it;
    /// none before they read one.
    fn read(&self) -> Option<(MessageId, Timestamp)>;
}

/// The app of `id` that messages come in, `name` as she and the person read
/// it: drawn by the icon and the tint named as its id, with its one view.
pub(crate) fn app(id: &str, name: &str) -> App {
    let manifest = Manifest::read(json!({
        "format": "project02.app.v1",
        "id": id,
        "name": name,
        "summary": SUMMARY,
        "version": "1.0.0",
        "icon": id,
        "tint": id,
        "wakes": false,
        "views": [{"id": VIEW, "title": name, "icon": id}],
        "opensOn": VIEW,
        "actions": [],
    }))
    .expect("an app messages come in keeps every rule an app's manifest does");

    App::chat(manifest)
}

/// The apps messages come in that are on her phone now, as `chats` says
/// them, Messages first.
pub(crate) fn apps(chats: &dyn Chats) -> Vec<App> {
    let named = chats.apps();

    named.ids().map(|id| app(id, named.name(id))).collect()
}

/// What `app`'s view shows her at `now`: the newest messages that went
/// through it, hers and the person's as bubbles, a long one as much of it
/// as a bubble shows, and a note of the day and the time, where the person
/// is in her calendar, above the first and above one sent on another day or
/// more than 15 minutes after the one before it; under her newest one, in
/// Messages a note of whether the person read it, as `chats` says, and in
/// another app that it was delivered; while there are none, one line
/// saying so.
pub(crate) fn screen(chats: &dyn Chats, app: &App, now: &Now) -> Screen {
    let said = chats.newest(app.id().as_str(), NEWEST);

    if said.is_empty() {
        return Screen {
            items: vec![ScreenItem::Text {
                header: None,
                text: NONE_YET.to_owned(),
            }],
            page: None,
        };
    }

    let read = if app.id().as_str() == MESSAGES {
        chats.read()
    } else {
        None
    };
    let newest_hers = said
        .iter()
        .rposition(|message| message.role == VisibleMessageRole::Character);
    let mut items = Vec::new();
    let mut before: Option<&HistoryMessage> = None;

    for (place, message) in said.iter().enumerate() {
        let at = wall(&message.sent_at, now);
        let passed = before.is_none_or(|before| {
            let then = wall(&before.sent_at, now);

            then.date() != at.date()
                || message.sent_at.unix_millis() - before.sent_at.unix_millis() > PAUSE_MILLIS
        });

        if passed {
            items.push(ScreenItem::Note {
                text: at.strftime("%A, %B %-d, %H:%M").to_string(),
            });
        }

        items.push(ScreenItem::Bubble {
            from: match message.role {
                VisibleMessageRole::Character => BubbleFrom::Her,
                VisibleMessageRole::User => BubbleFrom::Them,
            },
            text: bubbled(message.text.as_str()),
        });

        if newest_hers == Some(place) {
            items.push(ScreenItem::Note {
                text: read
                    .as_ref()
                    .and_then(|read| under(read, message, now))
                    .unwrap_or_else(|| DELIVERED.to_owned()),
            });
        }

        before = Some(message);
    }

    Screen { items, page: None }
}

/// `at` on the wall of her phone at `now`: where the person is, in her
/// calendar.
fn wall(at: &Timestamp, now: &Now) -> DateTime {
    now.clock().told(at).wall
}

/// `text` whole while a bubble shows it all, otherwise as much of it as it
/// shows, cut at a character and ended with an ellipsis.
fn bubbled(text: &str) -> String {
    if text.len() <= BUBBLE_BYTES {
        return text.to_owned();
    }

    let end = text
        .char_indices()
        .map(|(start, character)| start + character.len_utf8())
        .take_while(|&end| end <= BUBBLE_BYTES - ELLIPSIS.len())
        .last()
        .unwrap_or(0);

    format!("{}{ELLIPSIS}", &text[..end])
}
