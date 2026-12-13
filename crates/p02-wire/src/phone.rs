//! Her phone as a client reads it: her apps, what she has in front with
//! its screen, what she last did, what the person read of hers and what
//! rings; and one view's screen, on request. A screen is one piece of
//! data, which her phone reads from the app and her window draws: what the
//! window shows is what she reads.

use p02_core::{MessageId, Timestamp};
use p02_shared::Identifier;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::config::RoleModelProvider;

/// Her phone as it stands, read from her data whether she runs or not:
/// her apps, in her phone's order; what she has in front, none her home
/// screen; what she last did on it; the newest message of hers the person
/// read, none before they read one; and what rings, which nothing does but
/// while a ring's moment of hers runs.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(
    tag = "status",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
#[ts(optional_fields)]
pub enum PhoneOutcome {
    Ok {
        apps: Vec<PhoneApp>,
        // Boxed, since it holds her whole screen.
        #[serde(skip_serializing_if = "Option::is_none")]
        front: Option<Box<PhoneFront>>,
        #[serde(skip_serializing_if = "Option::is_none")]
        did: Option<PhoneDid>,
        #[serde(skip_serializing_if = "Option::is_none")]
        read: Option<PhoneRead>,
        ringing: Vec<PhoneRing>,
    },
    Refused {
        reason: PhoneRefusal,
        message: String,
    },
    /// Her phone could not be read.
    Failed { message: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum PhoneRefusal {
    UnknownCharacter,
    /// Her settings give her no phone.
    NoPhone,
}

/// An app on her phone as her window draws it and her settings show it:
/// the line she knows it by, its version and where it came from; whether
/// she and the person write to each other in it; its icon and the tint of
/// its tile, names of the page's own set, which falls back for one it does
/// not know; whether it says it wakes her, and whether the person lets it;
/// what it may do, and the person's account it uses, or how it signs in;
/// its views, in its order; and the view it opens on.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
pub struct PhoneApp {
    pub id: Identifier,
    pub name: String,
    pub summary: String,
    pub version: String,
    pub source: AppSource,
    /// Whether she and the person write to each other in it: Messages, or
    /// a connector's app while it carries her messages. A window draws such
    /// an app as their conversation, what went through it.
    pub messaging: bool,
    pub icon: String,
    pub tint: String,
    /// Whether it says it wakes her: only such an app sets a ring.
    pub wakes: bool,
    /// Whether the person lets it wake her: yes unless they said it may
    /// not.
    pub may_wake: bool,
    /// What it may do, a line each, as the App Store says it.
    pub it_may: Vec<String>,
    /// The account of the person's it uses, when it uses one by a key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account: Option<AppAccount>,
    /// How it signs in, when it asks a model through a connection of the
    /// person's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sign_in: Option<AppSignIn>,
    pub views: Vec<AppView>,
    pub opens_on: Identifier,
}

/// An account of the person's that an app uses by a key: the id her phone
/// knows it by, its name, and whether the person gave her phone its key.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct AppAccount {
    pub id: Identifier,
    pub name: String,
    pub has_key: bool,
}

/// How an app that asks a model signs in on her phone: the connections of
/// the person's it can sign in with now, in the AI Model page's order, and
/// the one it is signed in with, while it is.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
pub struct AppSignIn {
    pub connections: Vec<AppConnection>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signed_in: Option<AppSignedIn>,
}

/// A connection of the person's an app can sign in with: their service, by
/// the id the AI Model page knows it by, what that page calls it, the
/// models it offers, best first, and the one it asks until another is
/// chosen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct AppConnection {
    pub id: RoleModelProvider,
    pub name: String,
    pub models: Vec<AppModel>,
    pub default_model: String,
}

/// A model a connection offers: its id, and the name a person reads.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
pub struct AppModel {
    pub id: String,
    pub name: String,
}

/// The connection an app is signed in with, and the model it asks: the
/// one the person chose, else the one its connection starts with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
pub struct AppSignedIn {
    pub connection: RoleModelProvider,
    pub model: String,
}

/// Where an app on her phone came from: it comes with her phone, it is the
/// App Store's, or the person added it from a file nobody read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum AppSource {
    BuiltIn,
    Catalog,
    File,
}

/// A view of an app, which she opens it on: a tab, in the Clock.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
pub struct AppView {
    pub id: Identifier,
    pub title: String,
    pub icon: String,
}

/// The app and the view she has in front, and that view's screen, or,
/// when it cannot be shown, the sentence saying why in its place.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
pub struct PhoneFront {
    pub app_id: Identifier,
    pub view_id: Identifier,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub screen: Option<Screen>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// What she last did on her phone: the app, a few words in the past tense,
/// and when.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct PhoneDid {
    pub app_id: Identifier,
    pub words: String,
    pub at: Timestamp,
}

/// The newest message of hers the person has read, and when: her Messages
/// keeps it, as it says under her newest message there.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct PhoneRead {
    pub message_id: MessageId,
    pub at: Timestamp,
}

/// A ring the moment of hers that runs now tells her: its app's name, its
/// title, its body when it has one, and the time it was set for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
pub struct PhoneRing {
    pub app_name: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    pub at: Timestamp,
}

/// One view of an app on her phone, as a person looking around it sees it:
/// its screen, or why there is none. Looking changes nothing of hers.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(
    tag = "status",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum ScreenOutcome {
    Ok {
        screen: Screen,
    },
    Refused {
        reason: ScreenRefusal,
        message: String,
    },
    /// Her phone could not be read.
    Failed {
        message: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum ScreenRefusal {
    UnknownCharacter,
    /// Her settings give her no phone.
    NoPhone,
    UnknownApp,
    UnknownView,
    /// The app failed to show the view, which the message says.
    AppFailed,
}

/// What a view of an app shows: its pieces, top to bottom, and which page
/// of the view it is, when the view shows more than one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(optional_fields)]
pub struct Screen {
    pub items: Vec<ScreenItem>,
    /// Which page of its view this is, as the App Store's page of an app
    /// says that app's id; none for a view of one page. One page's rows
    /// are not another's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
}

/// A piece of a screen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
#[ts(optional_fields)]
pub enum ScreenItem {
    /// Rows on a card, under a header if it has one.
    List {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        header: Option<String>,
        rows: Vec<ScreenRow>,
    },
    /// One large reading, with a label above and a caption below if it has
    /// them.
    Readout {
        /// The thing's own id, which she passes to an action to change it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        /// The reading as of the call.
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        caption: Option<String>,
        /// How the reading moves, when it does.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        live: Option<LiveReading>,
    },
    /// Plain words: a line alone on a view with nothing in it yet, or a
    /// paragraph among other pieces, under a header when it has one, as a
    /// part of a view that holds nothing yet.
    Text {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        header: Option<String>,
        text: String,
    },
    /// An app's header: its tile, its name, a small line under it and its
    /// status, as a store's page of the app shows them.
    App {
        /// The app's own id, which she passes to an action.
        id: String,
        tile: ScreenTile,
        name: String,
        subtitle: String,
        status: String,
    },
    /// A thing at a glance: its title, one very large reading, a line
    /// saying how it is and a quieter line under that, as a place's weather
    /// heads its screen.
    Glance {
        title: String,
        /// The reading, very large.
        text: String,
        /// A line saying how it is.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        caption: Option<String>,
        /// A quieter line under the caption.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<String>,
    },
    /// 2 to 8 small readings side by side on one card, in equal columns, as
    /// the hours ahead.
    Strip { cells: Vec<ScreenCell> },
    /// 1 to 10 rows on one card, each a bar between its low and its high on
    /// a scale the rows share, as the days ahead.
    Ranges { rows: Vec<ScreenRange> },
    /// Two times of day side by side on one card, under a header if it has
    /// one, as when she winds down and when she gets up.
    Times {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        header: Option<String>,
        times: Vec<ScreenTime>,
    },
    /// What was typed into a box, such as a search's words, with an icon at
    /// its start when it names one: a name of the page's own set, which
    /// falls back for one it does not know.
    Field {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        icon: Option<String>,
    },
    /// A small quiet line under what it follows: a credit, or what
    /// something costs.
    Note { text: String },
    /// One turn of a conversation, as a chat draws it: words that are not
    /// blank, and whom they are from.
    Bubble { from: BubbleFrom, text: String },
    /// A month as a calendar draws it: its days laid into weeks from Monday,
    /// today marked and a dot under each day that holds something. At the
    /// head of its screen its name, with its year after it when it has
    /// one, is the view's title.
    Month {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        year: Option<String>,
        /// The weekday its first day falls on, 1 (Monday) to 7 (Sunday).
        begins: u32,
        /// How many days it has, 28 to 31.
        days: u32,
        /// Today's day, when today is in it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        today: Option<u32>,
        /// The days that hold something, each once and in order.
        marked: Vec<u32>,
    },
}

/// Whom a bubble's words are from: her, or the one she talks with there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "lowercase")]
pub enum BubbleFrom {
    Her,
    Them,
}

/// A row of a list: a title, a time or both.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(optional_fields)]
pub struct ScreenRow {
    /// The thing's own id, which she passes to an action to change it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// An app's tile at the row's start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tile: Option<ScreenTile>,
    /// A small line above.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// A small line below.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    /// A clock reading, shown large.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<String>,
    /// Plain text at the row's end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// A switch, shown on or off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub switch: Option<bool>,
    /// The address of the page the row is about, `https://` or `http://`
    /// and 2,048 characters at most: its title is drawn as a link.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// A cell of a strip: a small label over its value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct ScreenCell {
    pub label: String,
    pub value: String,
}

/// A row of ranges: its label, the words of its low and of its high, and
/// between them a bar from `from` to `to`, whole numbers from 0 to 100 on
/// the scale its rows share, `from` no greater than `to`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct ScreenRange {
    pub label: String,
    pub low: String,
    pub high: String,
    pub from: u32,
    pub to: u32,
}

/// A time of day of a times piece: its tile, its name beside it, and its
/// clock reading under them, large.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct ScreenTime {
    pub tile: ScreenTile,
    pub name: String,
    pub time: String,
}

/// An app's tile as a screen draws it: its icon and its tint, names of the
/// page's own set, as an app's on her home screen are.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct ScreenTile {
    pub icon: String,
    pub tint: String,
}

/// How a readout's reading moves, in milliseconds since the epoch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "counts", rename_all = "lowercase", deny_unknown_fields)]
pub enum LiveReading {
    /// The time since `from`.
    Up { from: i64 },
    /// The time left until `to`, out of a whole of `of` milliseconds.
    Down { to: i64, of: i64 },
}
