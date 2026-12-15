//! Her world as the person sees it: its places, the things in each, who is
//! where, doing what or asleep, what happened there, its plugins and what
//! is known about it, read whether she runs or not; and what came of the
//! person's hand in it, a thing left in a place with a note, a thing
//! removed, or a place, their say on whether a plugin of it may wake her,
//! and a plugin added from a file, looked at first, or removed. Each is
//! the person's own act, which asks nobody, and nothing tells her of it:
//! she finds what was left when she is next told what is around her there.
//! Its names and notes, and what she says she is doing, are in her
//! language, and each carries the person's form beside it when they read
//! another, as a message does; what is known about it is as its package
//! words it.

use p02_core::{SpeakerName, Timestamp};
use p02_shared::Identifier;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The world a character lives in as it stands; or why it was not read.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(
    tag = "status",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum WorldOutcome {
    // Boxed, since the view is many times the size of a refusal.
    Ok(Box<WorldView>),
    Refused {
        reason: WorldRefusal,
        message: String,
    },
    /// Her world could not be read.
    Failed {
        message: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum WorldRefusal {
    UnknownCharacter,
    /// She lives in no world here, her settings do not run it, or she is
    /// switched off.
    NoWorld,
}

/// Everything a person sees of a world: its id and name; its places in
/// their order, each with its things in the order they came; who is where
/// and since when, each character the home has by her display name; the
/// newest 200 lines of its journal, newest first; the kinds a thing can be
/// left as; its plugins, its package's, then those the person added, in
/// the order they added them; and its lore, the passages its package
/// holds, in their order, none when no package of it is here.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorldView {
    pub id: Identifier,
    pub name: WorldWords,
    pub places: Vec<WorldPlace>,
    pub characters: Vec<WorldCharacter>,
    pub journal: Vec<WorldEntry>,
    pub kinds: Vec<WorldKind>,
    pub plugins: Vec<WorldPlugin>,
    pub lore: Vec<WorldPassage>,
}

/// A name or a note of her world: `text`, as her world has it, which she
/// reads; and, as a message carries it, the person's form beside it while
/// they read another language than hers: what they wrote, `written`, of a
/// thing they left that her world has in her words, or her world's words
/// put into theirs, `translation`. Words that are the same in both have
/// `text` alone.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[ts(optional_fields)]
pub struct WorldWords {
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub written: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translation: Option<String>,
}

/// A place of a world: its id, its name, its icon and tint, names of the
/// page's own set, which falls back for one it does not know, the things
/// in it in the order they came, and whether her world comes with it.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorldPlace {
    pub id: Identifier,
    pub name: WorldWords,
    pub icon: String,
    pub tint: String,
    pub things: Vec<WorldThing>,
    /// Whether her world comes with it: only a place it does not come with
    /// can be removed, while nobody is in it.
    pub comes_with_world: bool,
}

/// A thing in a place: the id the world gave it, its name, icon and tint,
/// how many times it is enough for when it runs out, whom it is from, whom
/// the person left it for, by her id, when they left it for one of those
/// living there, when it came, the note the person left with it when they
/// wrote one, and, for a thing the person left, the characters who have
/// been told of it where it is. Until a character has, it is new to her;
/// what the world itself brought and what she made never are.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
pub struct WorldThing {
    pub id: String,
    pub name: WorldWords,
    pub icon: String,
    pub tint: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enough: Option<WorldEnough>,
    pub from: WorldHand,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#for: Option<Identifier>,
    pub came: Timestamp,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<WorldWords>,
    pub seen: Vec<Identifier>,
}

/// How many times a thing that runs out is enough for: how many of them
/// are left, of how many it was. Each use takes one, and the last takes the
/// thing.
#[derive(Clone, Copy, Debug, Serialize, JsonSchema, TS)]
pub struct WorldEnough {
    pub left: u32,
    pub of: u32,
}

/// A hand that changes a world: the world itself, the person, a
/// character, by her id, or one of the world's plugins, by its id and its
/// name. A thing is from one, and a line of the journal says whose deed it
/// was.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WorldHand {
    World,
    Person,
    Character { id: Identifier },
    Plugin { id: Identifier, name: String },
}

/// A character living in a world: her id and display name, the place she
/// is in, by its id, and since when; what she said she started doing, while
/// she does it, and since when she has been asleep, while she is. She is
/// never doing something while asleep.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
pub struct WorldCharacter {
    pub id: Identifier,
    pub display_name: SpeakerName,
    pub place: Identifier,
    pub since: Timestamp,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doing: Option<WorldDoing>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asleep_since: Option<Timestamp>,
}

/// What a character said she started doing, in her words, and since when.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
pub struct WorldDoing {
    pub what: WorldWords,
    pub since: Timestamp,
}

/// A line of a world's journal: when, whose deed it was, what happened,
/// the place and the thing it was about, on a line that says she started
/// doing something, what she started, in her words, and whether her world
/// was kept in step with what she wrote by it, absent when it was not.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
pub struct WorldEntry {
    pub when: Timestamp,
    pub who: WorldHand,
    pub what: WorldDeed,
    pub place: WorldNamed,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thing: Option<WorldNamed>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doing: Option<WorldWords>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>")]
    pub kept: bool,
}

/// What a line of the journal says happened: she went somewhere, made a
/// thing, used one or finished it, using the last of it, started doing
/// something, went to sleep, fell asleep or woke up; or the person left a
/// thing or removed one, or removed a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum WorldDeed {
    Went,
    Made,
    Used,
    Left,
    Removed,
    Started,
    WentToSleep,
    FellAsleep,
    WokeUp,
    Finished,
}

/// A place or a thing as a line of the journal names it: by its id, and by
/// the name it had then, with the person's form that name had then beside
/// it; or, for a line that kept none, that of the place or the thing of
/// that id while the world holds it by that name.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
pub struct WorldNamed {
    pub id: String,
    pub name: WorldWords,
}

/// A kind a thing can be left as: its id, the name a person reads, the
/// icon and the tint a thing of it is drawn with, and whether a thing of it
/// runs out, being enough for a number of times.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorldKind {
    pub id: Identifier,
    pub name: String,
    pub icon: String,
    pub tint: String,
    pub runs_out: bool,
}

/// A plugin of a world, the world read for her: its id, name, summary and
/// version; its icon and tint, names of the page's own set, which falls
/// back for one it does not know; what it may do, a line each; whether it
/// says it wakes her, and whether the person lets it; and whether the
/// person added it from a file.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorldPlugin {
    pub id: Identifier,
    pub name: String,
    pub summary: String,
    pub version: String,
    pub icon: String,
    pub tint: String,
    pub it_may: Vec<String>,
    /// Whether it says it wakes her: only such a plugin's rings give her a
    /// moment of her own.
    pub wakes: bool,
    /// Whether the person lets it wake her: yes unless they said it may
    /// not.
    pub may_wake: bool,
    /// Whether the person added it: only such a plugin can be removed.
    pub added: bool,
}

/// A passage of what is known about a world, as its package words it: its
/// name, its file's without `.md`; its title; the words that bring it to
/// her mind, in their order; and its text, its own line breaks and blank
/// lines kept.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
pub struct WorldPassage {
    pub name: String,
    pub title: String,
    pub words: Vec<String>,
    pub text: String,
}

/// A thing the person leaves her in a place of her world: its name, one
/// line of 128 characters at most; its kind, by the id of one of the
/// world's kinds; the place, by its id; their note, when they write one,
/// not blank and 280 characters at most, which may have several lines;
/// for a kind that runs out, how many times it is enough for, from 1 to 12,
/// once when they say nothing; and, when they leave it for one of those
/// living there, whom it is for, by her id.
#[derive(Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(optional_fields)]
pub struct LeaveThingBody {
    pub name: String,
    pub kind: String,
    pub place: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enough: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r#for: Option<String>,
}

/// What came of leaving her a thing: the thing as her world now holds it,
/// in her language; or why it was not left.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(
    tag = "status",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum LeaveThingOutcome {
    Ok {
        // Boxed, since a thing is many times the size of a refusal.
        thing: Box<WorldThing>,
    },
    /// Nothing was left.
    Refused {
        reason: LeaveThingRefusal,
        message: String,
    },
    /// Her world could not be read or written: it is as it was.
    Failed { message: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum LeaveThingRefusal {
    UnknownCharacter,
    /// She lives in no world here, her settings do not run it, or she is
    /// switched off.
    NoWorld,
    /// The world holds no place of that id.
    UnknownPlace,
    /// Nobody of that id lives there.
    NotLivingThere,
    /// The kind is none of the world's.
    UnknownKind,
    /// The name is not one line of 1 to 128 characters.
    InvalidName,
    /// The note is blank or longer than 280 characters.
    InvalidNote,
    /// A number of times outside 1 to 12, or for a kind that does not run
    /// out.
    InvalidEnough,
    /// The place holds the most things it can.
    NoRoom,
    /// Its name or its note could not be put into her language.
    NotTranslated,
}

/// What came of removing a thing from her world: it is gone, whoever it
/// was from; or why it was not removed.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(
    tag = "status",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RemoveThingOutcome {
    Ok,
    /// Nothing was removed.
    Refused {
        reason: RemoveThingRefusal,
        message: String,
    },
    /// Her world could not be read or written: it is as it was.
    Failed {
        message: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum RemoveThingRefusal {
    UnknownCharacter,
    /// She lives in no world here, her settings do not run it, or she is
    /// switched off.
    NoWorld,
    /// No place of the world holds a thing of that id.
    UnknownThing,
}

/// What came of removing a place from her world: it is gone, with what was
/// in it; or why it was not removed.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(
    tag = "status",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RemovePlaceOutcome {
    Ok,
    /// Nothing was removed.
    Refused {
        reason: RemovePlaceRefusal,
        message: String,
    },
    /// Her world could not be read or written: the place may still be
    /// there, with nothing in it.
    Failed {
        message: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum RemovePlaceRefusal {
    UnknownCharacter,
    /// She lives in no world here, her settings do not run it, or she is
    /// switched off.
    NoWorld,
    /// The world holds no place of that id.
    UnknownPlace,
    /// Her world comes with the place: it cannot be removed.
    ComesWithWorld,
    /// Someone living there is in the place.
    SomeoneThere,
}

/// The person's say on whether a plugin of her world may wake her.
#[derive(Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct PluginWakeBody {
    pub allowed: bool,
}

/// What came of the person's say on whether a plugin of her world may wake
/// her: it is kept; or why it is not.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(
    tag = "status",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum PluginWakeOutcome {
    Ok,
    Refused {
        reason: PluginWakeRefusal,
        message: String,
    },
    /// Her world could not be read or written: it is as it was.
    Failed {
        message: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum PluginWakeRefusal {
    UnknownCharacter,
    /// She lives in no world here, her settings do not run it, or she is
    /// switched off.
    NoWorld,
    /// Her world has no plugin of that id.
    UnknownPlugin,
    /// The plugin does not say it wakes her: its rings give her no moment.
    CannotWake,
}

/// What a plugin's file would add to her world, judged as adding it judges
/// it, with nothing written: what the plugin is and what it may do, a line
/// each; or why the file adds none.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(
    tag = "status",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum PluginPreviewOutcome {
    Ok {
        id: Identifier,
        name: String,
        summary: String,
        version: String,
        icon: String,
        tint: String,
        it_may: Vec<String>,
    },
    Refused {
        reason: PluginAddRefusal,
        message: String,
    },
    /// Her world could not be read.
    Failed { message: String },
}

/// What came of adding a plugin from a file to her world, for everyone
/// living there: its id, as her world now lists it; or why it was not
/// added.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(
    tag = "status",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum PluginAddOutcome {
    Ok {
        id: Identifier,
    },
    /// Nothing was written.
    Refused {
        reason: PluginAddRefusal,
        message: String,
    },
    /// Her world could not be read or written: it is as it was.
    Failed {
        message: String,
    },
}

/// Why a plugin's file is not added to her world, which a preview of it
/// says too.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum PluginAddRefusal {
    UnknownCharacter,
    /// She lives in no world here, her settings do not run it, or she is
    /// switched off.
    NoWorld,
    /// The file is not text, or makes no plugin.
    NotAPlugin,
    /// Her world comes with a plugin of that id.
    ComesWithWorld,
    /// Her world holds the most plugins the person adds.
    NoRoom,
}

/// What came of removing a plugin the person added from her world: it is
/// gone, with what it kept and what they said of it, and the things it
/// left are the world's own; or why it was not removed.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(
    tag = "status",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum PluginRemoveOutcome {
    Ok,
    /// Nothing was removed.
    Refused {
        reason: PluginRemoveRefusal,
        message: String,
    },
    /// Her world could not be read or written.
    Failed {
        message: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum PluginRemoveRefusal {
    UnknownCharacter,
    /// She lives in no world here, her settings do not run it, or she is
    /// switched off.
    NoWorld,
    /// The person added no plugin of that id to her world.
    UnknownPlugin,
    /// The plugin comes with her world: it cannot be removed.
    ComesWithWorld,
}
