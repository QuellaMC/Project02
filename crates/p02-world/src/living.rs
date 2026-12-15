//! A world as it lives in the home, among the files its caller hands in
//! under their lease: `world.json`, its name, its places and each character
//! who lives or lived there, where she is and since when, what she is
//! doing, whether she sleeps and how her needs stand;
//! `places/<place id>.json`, the things in a place; `journal.jsonl`, what
//! happened there, a line each; `plugins/<plugin id>.json`, what each of
//! its plugins that has begun there keeps; and `plugins.json`, what the
//! person said of its plugins, with the file of each they added. It is made
//! from the world's package the first time it is read, and from then on
//! stands by itself, read with no package at hand, when its package's
//! plugins do not run.
//! Documents are replaced whole, the journal is only appended to, and every
//! read is forgiving: what cannot be used is passed over and said, and the
//! rest of the world works.
//!
//! It is read for one character who lives there, and what is done in it is
//! done by her, by the person or by one of its plugins. Whoever reads it
//! says who lives there now, she among them, which the world never keeps a
//! list of: a character it keeps who lives there no longer is left as she
//! is, and when she lives there again she is where she was, none of the
//! time between counted for her. A read brings the world up to the instant
//! it is handed: each plugin that has not begun there begins, and then what
//! happened by itself since, to each living there and at each time of a
//! plugin's that came due, is worked out in the order of its instants and
//! written, the journal's lines in that order. Whatever changes it first
//! brings everyone living there up to the instant it is handed.
//!
//! Its words are hers. Beside a name the person did not write, the world
//! keeps their words for it once they are made, and which language the
//! person's setting said they were made in; beside a thing the person left
//! in other words than hers, what they wrote. Their words for what she said
//! she is doing, or started, are kept in one table of its own file, by her
//! words, since a line of the journal is never written again: only those
//! that what each character is doing and the journal's newest lines still
//! say.

use std::collections::BTreeMap;
use std::iter;
use std::rc::Rc;
use std::sync::Arc;

use p02_box::Now;
use p02_contracts::{LeasedFiles, StoreError};
use p02_core::{
    Calendar, LanguageTag, SpeakerName, Timestamp, VisibleText, WallClock, where_they_are,
};
use p02_shared::Identifier;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::added::{Plugins, Said};
use crate::body::{NeedsNow, Relief, Resident};
use crate::calendar;
use crate::definition::{PlaceDefinition, WorldDefinition};
use crate::host::Host;
use crate::kept::Kept;
use crate::kind::{Kind, PLAIN_ICON, PLAIN_TINT};
use crate::need::NeedsDefinition;
use crate::plugin::{BEGAN, Plugin, RANG, TELLING, TELLS, USED};

const WORLD: &str = "world.json";
const JOURNAL: &str = "journal.jsonl";

/// The most places a world holds, and the most things a place holds: what
/// keeps each document within the store's limits.
const MOST_PLACES: usize = 64;
const MOST_THINGS: usize = 64;

/// The most rings of its plugins' a read runs: what is left waits for the
/// next.
const MOST_RUNG: usize = 64;

/// The longest note the person leaves with a thing, in characters.
const MOST_NOTE: usize = 280;

/// The most times a thing is enough for.
pub const MOST_TIMES: u32 = 12;

/// How many of the journal's newest lines a person sees.
const NEWEST_LINES: usize = 200;

const UNREAD_WORLD: &str =
    "the world's own file does not read, and the world was made again from its package";

/// Why a world is not read: its own file is missing or does not read, and
/// no package of it is at hand to make it from.
#[derive(Debug, thiserror::Error)]
#[error(
    "the world's own file is missing or does not read, and no package of it is here to make it \
     from"
)]
struct Unmade;

/// Why a world is not read for a character: she does not live there now.
#[derive(Debug, thiserror::Error)]
#[error("she does not live in this world now")]
struct NotResident;

/// A place in a world: its id, its name, the icon and the tint it is drawn
/// with, and the person's words for its name, once they are made.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    id: Identifier,
    name: String,
    icon: String,
    tint: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    translation: Option<String>,
}

/// A thing in a place: its own id, which the world gave it, its name, the
/// icon and the tint it is drawn with, its kind, how many times it is
/// enough for when it is food or drink that did not come with the world,
/// whom it is from and when it came, and, for a thing the person left or a
/// plugin put, the characters who have seen it; a thing the person left
/// also has whom it is for, when they left it for one of those living
/// there, their note, when they wrote one, and what they wrote of each that
/// was put into her language; any other has the person's words for its
/// name, once they are made.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Thing {
    id: String,
    name: String,
    icon: String,
    tint: String,
    #[serde(default)]
    kind: Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    enough: Option<Enough>,
    from: Hand,
    #[serde(default, rename = "for", skip_serializing_if = "Option::is_none")]
    for_whom: Option<Identifier>,
    came: Timestamp,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    note: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    seen: Vec<Identifier>,
    #[serde(default, skip_serializing_if = "Written::is_empty")]
    written: Written,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    translation: Option<String>,
}

/// How many times a thing that runs out is enough for: how many of them
/// are left, of how many it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Enough {
    pub left: u32,
    pub of: u32,
}

/// What the person wrote of a thing they left, where her world has it in
/// other words, hers: its name, and their note.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Written {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// A thing the person leaves her, as her world will keep it: its name, its
/// kind, how many times it is enough for when it runs out, whom it is for,
/// by her id, when they say, and their note, when they wrote one, in her
/// language once they are put into it, with what the person wrote beside
/// each that was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Leaving {
    name: SpeakerName,
    kind: Kind,
    enough: Option<Enough>,
    for_whom: Option<String>,
    note: Option<String>,
    written: Written,
}

/// A hand that changes a world: the world itself, the person, a character,
/// by id, or one of the world's plugins, by its id. A thing is from one,
/// and a line of the journal says whose deed it was.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hand {
    World,
    Person,
    Character(Identifier),
    Plugin(Identifier),
}

/// What a line of the journal says happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Deed {
    Went,
    Made,
    Used,
    Left,
    Removed,
    /// She said what she started doing.
    Started,
    /// She went to sleep.
    WentToSleep,
    /// Her tiredness was full, and she fell asleep by herself.
    FellAsleep,
    /// She woke: rested, by herself, or to do something.
    WokeUp,
    /// She used the last of a thing, which is gone.
    Finished,
}

/// A line of a world's journal: when, whose deed it was, what happened,
/// the place and the thing it was about, what she started on a line that
/// says she did, when it keeps the person's words for a name, the language
/// they are in, as their setting said it when they were made, none for
/// Automatic, and whether it was written from her words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub when: Timestamp,
    pub who: Hand,
    pub what: Deed,
    pub place: Named,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thing: Option<Named>,
    /// What she started, in her words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doing: Option<String>,
    #[serde(
        default,
        rename = "translatedInto",
        skip_serializing_if = "Option::is_none"
    )]
    pub translated_into: Option<LanguageTag>,
    /// Whether her world was kept in step with what she wrote by this
    /// line: she said she did it, and did not do it in her world herself.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub kept: bool,
}

/// A place or a thing as a line of the journal names it: by its id, and by
/// the name it had then, with the person's form of that name beside it
/// when it had one: what the person wrote of a thing they left, or the
/// person's words kept for a name they did not write.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Named {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub written: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub translation: Option<String>,
}

/// A world as its files keep it, read for one character who lives there,
/// and what of them did not read, a sentence each: its name, and the
/// person's words for it, once they are made; its places; each character
/// who lives or lived there; the person's words for what is done there, by
/// her words; the language the person's words kept with it are in, as
/// their setting said it when they were made, none for Automatic; whom it
/// is read for, with what her package says of her needs when it says she
/// has any; whether anything happened there by itself since it was last
/// written; whether what she does in it is kept from her words; its
/// plugins, its package's while the package is at hand, then those the
/// person added; and its calendar, which they read the time in.
#[derive(Debug)]
pub struct LivingWorld {
    name: String,
    translation: Option<String>,
    places: Vec<Place>,
    characters: BTreeMap<Identifier, Resident>,
    doing_translations: BTreeMap<String, String>,
    translated_into: Option<LanguageTag>,
    passed_over: Vec<String>,
    her: Identifier,
    her_needs: Option<NeedsDefinition>,
    happened_by_itself: bool,
    kept: bool,
    plugins: Plugins,
    calendar: Calendar,
}

/// The world's things as a call of one of its plugins reaches them, the
/// plugin of id `plugin`, at `at`, the instant of the call: every place of
/// the world called `world`, with what is in it, and what the call put and
/// took there, each with the index of its place.
#[derive(Clone, Debug)]
pub(crate) struct Things {
    world: String,
    plugin: Identifier,
    at: Timestamp,
    places: Vec<(Place, Vec<Thing>)>,
    done: Vec<(Deed, usize, Thing)>,
}

/// A thing a plugin puts in her world, as its call hands it: the id of the
/// place, its name, and, when it has them, the name of its kind, how many
/// times it is enough for, and the names of its icon and its tint.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Putting {
    place: String,
    name: String,
    kind: Option<String>,
    enough: Option<u32>,
    pub(crate) icon: Option<String>,
    pub(crate) tint: Option<String>,
}

/// What a call of a plugin's that succeeded came to: its answer, what the
/// plugin keeps after it, and the journal's lines of what it put and took.
struct Acted<T> {
    answer: T,
    kept: Kept,
    lines: Vec<Entry>,
}

/// `world.json` as it is written.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Document<'a> {
    name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    translation: Option<&'a str>,
    places: &'a [Place],
    characters: &'a BTreeMap<Identifier, Resident>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    doing_translations: &'a BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    translated_into: Option<&'a LanguageTag>,
}

/// Where she is, as she is told of it: her place, what is in it in the
/// order it came, each thing as it stood before she was told, so that what
/// was new to her says so, the world's other places, in its order, and
/// each other character living there who is in that place with her, by her
/// id: where the rest are, nothing tells her.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Here {
    pub place: Place,
    pub things: Vec<Thing>,
    pub others: Vec<Place>,
    pub with_her: Vec<Identifier>,
}

/// Everything a person sees of a world: its name, its places in their
/// order, each with what is in it in the order it came, each character
/// living there now, where she is, what she is doing and whether she
/// sleeps, the newest lines of its journal, newest first, and its plugins
/// in their order; with the person's words kept for the names they did not
/// write, and for what is done there, while those are in the language they
/// read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct View {
    pub name: String,
    /// The person's words for its name.
    pub translation: Option<String>,
    pub places: Vec<(Place, Vec<Thing>)>,
    pub characters: BTreeMap<Identifier, Resident>,
    pub journal: Vec<Entry>,
    /// The person's words for what a character is doing, and for what a
    /// line of the journal says she started, by her words.
    pub doing_translations: BTreeMap<String, String>,
    pub plugins: Vec<PluginView>,
}

/// A plugin of a world as a person sees it, the world read for her: the
/// plugin; whether the person added it, which only those can remove; and
/// whether it may wake her, yes unless they said it may not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginView {
    pub plugin: Arc<Plugin>,
    pub added: bool,
    pub may_wake: bool,
}

/// A thing she made, or the one already there that her words mean, and
/// the place it is in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    pub place: Place,
    pub thing: Thing,
}

/// A thing she used, as it is after: one time fewer left of what runs out,
/// none when she used the last of it and it is gone; the place it was in;
/// and, for a thing a plugin put, what the plugin answered, when it
/// answered a line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Used {
    pub place: Place,
    pub thing: Thing,
    pub then: Option<String>,
}

/// What does not happen in her world, said to her, or the world's files
/// failing.
#[derive(Debug, thiserror::Error)]
pub enum WorldError {
    #[error("a name is one line of 1 to 128 characters")]
    Name,
    #[error("what you are doing is said in one line of 1 to 128 characters")]
    Doing,
    #[error(transparent)]
    Times(#[from] TimesError),
    #[error("your world has room for no more places: it holds {MOST_PLACES}")]
    NoRoomForPlace,
    #[error("{place} has room for no more things: it holds {MOST_THINGS}")]
    NoRoomForThing { place: String },
    /// Nothing where she is goes by the name she gave, `here` being what
    /// does, by name.
    #[error("there is no \"{thing}\" here")]
    NotHere { thing: String, here: Vec<String> },
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// Why a thing is not enough for the number of times it was given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TimesError {
    #[error("only food and drink are enough for a number of times")]
    DoesNotRunOut,
    #[error("a thing is enough for 1 to {MOST_TIMES} times")]
    OutOfRange,
}

/// Why a thing the person leaves is not left, said to them, or the world's
/// files failing.
#[derive(Debug, thiserror::Error)]
pub enum LeaveError {
    #[error("there is no place \"{place}\" in {world}")]
    NoPlace { place: String, world: String },
    #[error("there is no character \"{character}\" living in {world}")]
    NotLivingThere { character: String, world: String },
    #[error("a name is one line of 1 to 128 characters")]
    Name,
    #[error("there is no kind of thing \"{kind}\"")]
    NoKind { kind: String },
    #[error("a note is not blank, and is {MOST_NOTE} characters at most")]
    Note,
    #[error("{place} has room for no more things: it holds {MOST_THINGS}")]
    NoRoom { place: String },
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// Why a thing the person removes is not removed, said to them, or the
/// world's files failing.
#[derive(Debug, thiserror::Error)]
pub enum RemoveError {
    #[error("there is no thing \"{thing}\" in {world}")]
    NoThing { thing: String, world: String },
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// Why a place the person removes is not removed, said to them, or the
/// world's files failing.
#[derive(Debug, thiserror::Error)]
pub enum RemovePlaceError {
    #[error("there is no place \"{place}\" in {world}")]
    NoPlace { place: String, world: String },
    #[error("{place} comes with her world and cannot be removed")]
    ComesWithWorld { place: String },
    /// `there`: those living there who are in it, by id, for the caller to
    /// name.
    #[error("{place} cannot be removed while anyone living there is in it")]
    SomeoneThere {
        place: String,
        there: Vec<Identifier>,
    },
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// Why the person's change to her needs is not made, said to them, or the
/// world's files failing.
#[derive(Debug, thiserror::Error)]
pub enum NeedsError {
    #[error("she has no needs")]
    NoNeeds,
    #[error("she has no need \"{need}\"")]
    NoNeed { need: String },
    #[error("there is no speed \"{speed}\"")]
    NoSpeed { speed: String },
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl Place {
    #[must_use]
    pub fn id(&self) -> &Identifier {
        &self.id
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn icon(&self) -> &str {
        &self.icon
    }

    #[must_use]
    pub fn tint(&self) -> &str {
        &self.tint
    }

    /// The person's words for its name, once they are made.
    #[must_use]
    pub fn translation(&self) -> Option<&str> {
        self.translation.as_deref()
    }

    pub(crate) fn of(definition: &PlaceDefinition) -> Self {
        Self {
            id: definition.id.clone(),
            name: definition.name.as_str().to_owned(),
            icon: definition
                .icon
                .clone()
                .unwrap_or_else(|| PLAIN_ICON.to_owned()),
            tint: definition
                .tint
                .clone()
                .unwrap_or_else(|| PLAIN_TINT.to_owned()),
            translation: None,
        }
    }

    /// The document that keeps the things in it.
    fn file(&self) -> String {
        things_file(&self.id)
    }
}

impl Thing {
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn icon(&self) -> &str {
        &self.icon
    }

    #[must_use]
    pub fn tint(&self) -> &str {
        &self.tint
    }

    #[must_use]
    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// How many times it is enough for, when it runs out: what her world
    /// itself brought never does.
    #[must_use]
    pub fn enough(&self) -> Option<Enough> {
        self.enough
    }

    /// Whom it is from.
    #[must_use]
    pub fn from(&self) -> &Hand {
        &self.from
    }

    /// Whom it is for, when the person left it for one of those living
    /// there.
    #[must_use]
    pub fn for_whom(&self) -> Option<&Identifier> {
        self.for_whom.as_ref()
    }

    /// When it came.
    #[must_use]
    pub fn came(&self) -> &Timestamp {
        &self.came
    }

    /// The note the person left with it, when they wrote one.
    #[must_use]
    pub fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }

    /// The characters who have been told of it where it is, for a thing the
    /// person left or a plugin put.
    #[must_use]
    pub fn seen(&self) -> &[Identifier] {
        &self.seen
    }

    /// What the person wrote of it, where her world has it in her words.
    #[must_use]
    pub fn written(&self) -> &Written {
        &self.written
    }

    /// The person's words for its name, once they are made: for a thing
    /// the person did not leave.
    #[must_use]
    pub fn translation(&self) -> Option<&str> {
        self.translation.as_deref()
    }

    /// Whether it is new to `character`: the person left it or a plugin put
    /// it, and she has not been told of it where it is. What the world
    /// itself brought and what she made never are.
    #[must_use]
    pub fn is_new_to(&self, character: &Identifier) -> bool {
        matches!(self.from, Hand::Person | Hand::Plugin(_)) && !self.seen.contains(character)
    }

    /// A thing called `name` of `kind`, drawn as its kind is, from `from`,
    /// which came at `came` and never runs out.
    fn new(name: &str, kind: Kind, from: Hand, came: &Timestamp) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            name: name.to_owned(),
            icon: kind.icon().to_owned(),
            tint: kind.tint().to_owned(),
            kind,
            enough: None,
            from,
            for_whom: None,
            came: came.clone(),
            note: None,
            seen: Vec::new(),
            written: Written::default(),
            translation: None,
        }
    }
}

impl Enough {
    /// How many times a thing of `kind` is enough for: `times`, from 1 to
    /// 12, when it runs out, once when no number of times is given, and
    /// none for a kind that does not run out.
    fn of(kind: Kind, times: Option<u32>) -> Result<Option<Self>, TimesError> {
        let Some(times) = times else {
            return Ok(Self::once(kind));
        };

        if !kind.runs_out() {
            return Err(TimesError::DoesNotRunOut);
        }

        if !(1..=MOST_TIMES).contains(&times) {
            return Err(TimesError::OutOfRange);
        }

        Ok(Some(Self {
            left: times,
            of: times,
        }))
    }

    /// Once, for a thing of `kind` given no number of times, when it runs
    /// out.
    fn once(kind: Kind) -> Option<Self> {
        kind.runs_out().then_some(Self { left: 1, of: 1 })
    }
}

impl Written {
    fn is_empty(&self) -> bool {
        self.name.is_none() && self.note.is_none()
    }
}

impl Leaving {
    /// What the person leaves as they wrote it: a name, one line of 1 to
    /// 128 characters; one of the kinds, by its name, enough for once when
    /// it runs out; their note when they wrote one, kept with its line
    /// endings `\n` and its ends trimmed, not blank and 280 characters at
    /// most; and whom it is for when they say, by her id, which the world
    /// judges when it is left.
    ///
    /// # Errors
    ///
    /// [`LeaveError::Name`], [`LeaveError::NoKind`] or [`LeaveError::Note`],
    /// for the first of these rules broken.
    pub fn new(
        name: &str,
        kind: &str,
        note: Option<&str>,
        for_whom: Option<&str>,
    ) -> Result<Self, LeaveError> {
        let name = trimmed_name(name).ok_or(LeaveError::Name)?;
        let kind = Kind::named(kind).ok_or_else(|| LeaveError::NoKind {
            kind: kind.to_owned(),
        })?;
        let note = note.map(written).transpose()?;

        Ok(Self {
            name,
            kind,
            enough: Enough::once(kind),
            for_whom: for_whom.map(str::to_owned),
            note,
            written: Written::default(),
        })
    }

    /// It enough for `times` times.
    ///
    /// # Errors
    ///
    /// [`TimesError`] for a kind that does not run out, or `times` outside
    /// 1 to 12.
    pub fn enough_for(self, times: u32) -> Result<Self, TimesError> {
        Ok(Self {
            enough: Enough::of(self.kind, Some(times))?,
            ..self
        })
    }

    /// Its words, which are put into her language: its name, then its note
    /// when it has one.
    #[must_use]
    pub fn words(&self) -> Vec<&str> {
        iter::once(self.name.as_str())
            .chain(self.note.as_deref())
            .collect()
    }

    /// It in her language, `hers` her words for [`Leaving::words`] in their
    /// order: each that is not what the person wrote takes its place, and
    /// what they wrote is kept beside it.
    ///
    /// # Errors
    ///
    /// [`LeaveError::Name`] or [`LeaveError::Note`] when her words for its
    /// name or its note break the rule of a name or a note.
    pub fn in_her_language(self, hers: Vec<String>) -> Result<Self, LeaveError> {
        let mut hers = hers.into_iter();
        let name = match hers.next() {
            Some(name) => trimmed_name(&name).ok_or(LeaveError::Name)?,
            None => self.name.clone(),
        };
        let note = match (&self.note, hers.next()) {
            (Some(_), Some(note)) => Some(written(&note)?),
            (note, _) => note.clone(),
        };

        Ok(Self {
            written: Written {
                name: (name != self.name).then(|| self.name.as_str().to_owned()),
                note: self
                    .note
                    .clone()
                    .filter(|wrote| note.as_ref() != Some(wrote)),
            },
            name,
            kind: self.kind,
            enough: self.enough,
            for_whom: self.for_whom,
            note,
        })
    }
}

impl View {
    /// The words the person did not write that no words of theirs are kept
    /// for, each once: the names of the world, of its places and of its
    /// things from any hand but the person's, in the view's order; then
    /// what each character living there is doing, and what the journal's
    /// lines say she started, newest first.
    #[must_use]
    pub fn untranslated(&self) -> Vec<&str> {
        let in_places = self.places.iter().flat_map(|(place, things)| {
            iter::once((&place.name, &place.translation)).chain(
                things
                    .iter()
                    .filter(|thing| thing.from != Hand::Person)
                    .map(|thing| (&thing.name, &thing.translation)),
            )
        });
        let names = iter::once((&self.name, &self.translation))
            .chain(in_places)
            .filter(|(_, translation)| translation.is_none())
            .map(|(name, _)| name.as_str());
        let doing = doings(&self.characters, &self.journal)
            .filter(|what| !self.doing_translations.contains_key(*what));
        let mut untranslated: Vec<&str> = Vec::new();

        for words in names.chain(doing) {
            if !untranslated.contains(&words) {
                untranslated.push(words);
            }
        }

        untranslated
    }
}

impl Things {
    /// Puts `putting` at the place it names, from the plugin, at the call's
    /// instant: drawn with the icon and the tint it names, else as its kind
    /// is, and enough for once when it runs out and no number of times is
    /// given, as a thing the person leaves is.
    ///
    /// # Errors
    ///
    /// Why it is not put, in a sentence: a place the world does not hold, a
    /// name that is not one line of 1 to 128 characters, a kind there is
    /// not, a number of times it is not enough for, or a place that holds
    /// the most it can.
    pub(crate) fn put(&mut self, putting: Putting) -> Result<(), String> {
        let Putting {
            place,
            name,
            kind,
            enough,
            icon,
            tint,
        } = putting;
        let index = self.place(&place)?;
        let name = trimmed_name(&name).ok_or_else(|| LeaveError::Name.to_string())?;
        let kind = match kind {
            None => Kind::OTHER,
            Some(kind) => {
                Kind::named(&kind).ok_or_else(|| LeaveError::NoKind { kind }.to_string())?
            }
        };
        let enough = Enough::of(kind, enough).map_err(|error| error.to_string())?;
        let (place, things) = &mut self.places[index];

        if things.len() >= MOST_THINGS {
            return Err(LeaveError::NoRoom {
                place: place.name.clone(),
            }
            .to_string());
        }

        let thing = Thing {
            icon: icon.unwrap_or_else(|| kind.icon().to_owned()),
            tint: tint.unwrap_or_else(|| kind.tint().to_owned()),
            enough,
            ..Thing::new(
                name.as_str(),
                kind,
                Hand::Plugin(self.plugin.clone()),
                &self.at,
            )
        };

        things.push(thing.clone());
        self.done.push((Deed::Left, index, thing));
        Ok(())
    }

    /// Takes away the first of the plugin's own things called `name` in any
    /// case at the place of id `place`: whether there was one.
    ///
    /// # Errors
    ///
    /// That the world holds no place of that id, in a sentence.
    pub(crate) fn take(&mut self, place: &str, name: &str) -> Result<bool, String> {
        let index = self.place(place)?;
        let its = Hand::Plugin(self.plugin.clone());
        let things = &mut self.places[index].1;
        let Some(found) = things
            .iter()
            .position(|thing| thing.from == its && same(&thing.name, name.trim()))
        else {
            return Ok(false);
        };
        let taken = things.remove(found);

        self.done.push((Deed::Removed, index, taken));
        Ok(true)
    }

    /// The plugin's own things in every place, in the world's order and the
    /// order they came, each as [`shown`] gives it.
    pub(crate) fn list(&self) -> Vec<Value> {
        let its = Hand::Plugin(self.plugin.clone());

        self.places
            .iter()
            .flat_map(|(place, things)| {
                things
                    .iter()
                    .filter(|thing| thing.from == its)
                    .map(move |thing| shown(place, thing))
            })
            .collect()
    }

    /// Where the place of id `place` is among the world's places.
    fn place(&self, place: &str) -> Result<usize, String> {
        self.places
            .iter()
            .position(|(held, _)| held.id.as_str() == place)
            .ok_or_else(|| {
                LeaveError::NoPlace {
                    place: place.to_owned(),
                    world: self.world.clone(),
                }
                .to_string()
            })
    }
}

impl LivingWorld {
    /// The world as `files` keep it, read at `now` for `her`, whose package
    /// says `her_needs` of her needs, none when it says she has none: made
    /// from `package`, the world's package, the first time it is read, and
    /// from then on as they keep it, with or without a package at hand. A
    /// world whose own file does not read is made again from its package,
    /// and each of its places keeps the things it keeps. `residents` live
    /// there now, she among them: each of them it keeps not yet lives at
    /// its first place from `now` on; each it keeps who lived there no
    /// longer lives there again, where she was; the world is brought up to
    /// `now`, each of its plugins that has not begun there beginning, and
    /// each ring of theirs that came due ringing at its own time, in order
    /// with what happened by itself to everyone living there; and everyone
    /// else it keeps lives there no longer from `now` on. Her needs are
    /// made to agree with her package; every other character's needs stay
    /// as they are kept, or unmade, since her package is not at hand. Its
    /// plugins are its package's while it is at hand, then those the person
    /// added, in the order they added them, and read the time in its
    /// calendar; one the person added whose file is gone or makes no plugin
    /// is passed over and said.
    ///
    /// # Errors
    ///
    /// The store's, when it fails, when she is not among `residents`, or
    /// when the world is to be made and no package is at hand.
    pub fn read(
        files: &mut dyn LeasedFiles,
        package: Option<&WorldDefinition>,
        her: &Identifier,
        her_needs: Option<&NeedsDefinition>,
        residents: &[Identifier],
        now: &Timestamp,
    ) -> Result<Self, StoreError> {
        if !residents.contains(her) {
            return Err(StoreError::Store(Box::new(NotResident)));
        }

        let document = files.read_json(WORLD)?;
        let kept = document
            .as_ref()
            .and_then(|document| Self::kept(document, her, her_needs));
        let (mut world, mut changed) = match (kept, package) {
            (Some(world), _) => (world, false),
            (None, Some(package)) => {
                let mut made = Self::made(files, package, her, her_needs, now)?;

                if document.is_some() {
                    made.passed_over.push(UNREAD_WORLD.to_owned());
                }

                (made, true)
            }
            (None, None) => return Err(StoreError::Store(Box::new(Unmade))),
        };

        let (plugins, passed_over) = Plugins::read(files, package)?;

        world.plugins = plugins;
        world.passed_over.extend(passed_over);
        world.calendar = calendar(files, package, now.in_zone(where_they_are()).date())?;

        let (lines, moved) = world.live(files, residents, now)?;

        changed |= moved;
        changed |= world.her_mut().agree(her_needs, now);
        world.record(files, changed || !lines.is_empty(), &lines)?;
        Ok(world)
    }

    /// `her` lives in the world `files` keep no longer, from `now` on, as a
    /// read that does not find her among those living there has it:
    /// everyone living there is brought up to `now` first, her among them,
    /// and her record then stands as it is. Whether she lived there until
    /// then; nothing is written when she did not, or the world's own file
    /// does not read.
    ///
    /// # Errors
    ///
    /// The store's, when it fails.
    pub fn left(
        files: &mut dyn LeasedFiles,
        her: &Identifier,
        now: &Timestamp,
    ) -> Result<bool, StoreError> {
        let kept = files
            .read_json(WORLD)?
            .and_then(|document| Self::kept(&document, her, None));
        let Some(mut world) =
            kept.filter(|world| world.characters.get(her).is_some_and(Resident::lives_there))
        else {
            return Ok(false);
        };
        let lines = world.lived(now);

        world.her_mut().moved_out(now);
        world.record(files, true, &lines)?;
        Ok(true)
    }

    /// What of its files did not read and was passed over, a sentence each.
    #[must_use]
    pub fn passed_over(&self) -> &[String] {
        &self.passed_over
    }

    /// Its plugins, its package's while the package is at hand, then those
    /// the person added, in the order they added them.
    #[must_use]
    pub fn plugins(&self) -> &[Arc<Plugin>] {
        &self.plugins.all
    }

    /// Whether anything happened by itself to anyone living there, found
    /// as the world was brought up to an instant: when it was read, or
    /// since.
    #[must_use]
    pub fn happened_by_itself(&self) -> bool {
        self.happened_by_itself
    }

    /// Whether she is asleep, as she was the last time the world was
    /// brought up to an instant: when it was read, or since.
    #[must_use]
    pub fn is_asleep(&self) -> bool {
        self.her().is_asleep()
    }

    /// Her, as she was the last time the world was brought up to an
    /// instant: where she is, what she is doing, whether she sleeps, and
    /// since when.
    #[must_use]
    pub fn her(&self) -> &Resident {
        &self.characters[&self.her]
    }

    /// What she does in it from now on is kept from her words, rather than
    /// done by her in it: the lines her deeds write say so, and so do those
    /// of the waking they cause, but not what happens by itself meanwhile;
    /// where she goes, what is new to her stays new, since she is not told
    /// of it; and nothing is made that is already where she is, since her
    /// words may say again what her world already shows.
    pub fn kept_from_her_words(&mut self) {
        self.kept = true;
    }

    /// Where she is and what is there, at `now`, as she is told of it: what
    /// was new to her there she has seen from now on.
    ///
    /// # Errors
    ///
    /// The store's, when it fails.
    pub fn here(
        &mut self,
        files: &mut dyn LeasedFiles,
        now: &Timestamp,
    ) -> Result<Here, StoreError> {
        self.settle(files, now)?;

        let place = self.her_place().clone();

        self.told(files, place)
    }

    /// What each of its plugins that tells her anything tells her at `now`,
    /// where she is, in their order: the plugin's id and its lines. A
    /// plugin whose call fails tells nothing, and its failure is said among
    /// what was passed over.
    ///
    /// # Errors
    ///
    /// The store's, when it fails.
    pub fn tells(
        &mut self,
        files: &dyn LeasedFiles,
        now: &Timestamp,
    ) -> Result<Vec<(Identifier, Vec<String>)>, StoreError> {
        let argument = json!({"her": {"id": self.her, "place": self.her().place}});
        let mut told = Vec::new();

        for plugin in self.plugins.all.clone() {
            if !plugin.exports(TELLS) {
                continue;
            }

            let kept = Kept::read(files, plugin.id())?.unwrap_or_default();
            let host = self.host(files, &plugin, kept, now, Some(TELLING))?;

            match plugin.tells(&host, &argument) {
                Ok(lines) if lines.is_empty() => {}
                Ok(lines) => told.push((plugin.id().clone(), lines)),
                Err(failure) => self.passed_over.push(failure),
            }
        }

        Ok(told)
    }

    /// She goes to `place` at `now`: a place of the world's, named by its id
    /// or its name in any case, or else somewhere new of that name, which
    /// the world then holds. Going to another place ends what she was
    /// doing; going where she is moves nothing. She is told what is where
    /// she is then, as [`LivingWorld::here`] tells her, unless it is kept
    /// from her words.
    ///
    /// # Errors
    ///
    /// [`WorldError::Name`] for a new place's name that is not one line of
    /// 1 to 128 characters, [`WorldError::NoRoomForPlace`] once the world
    /// holds the most it can, or the store's.
    pub fn go(
        &mut self,
        files: &mut dyn LeasedFiles,
        place: &str,
        now: &Timestamp,
    ) -> Result<Here, WorldError> {
        self.settle(files, now)?;

        let named = place.trim();
        let found = self
            .places
            .iter()
            .find(|place| same(place.id.as_str(), named) || same(&place.name, named))
            .cloned();
        let place = match found {
            Some(place) => place,
            None => self.found(named)?,
        };
        let mut lines: Vec<Entry> = self.woken(now).into_iter().collect();

        if self.her().place != place.id {
            self.her_mut().went(place.id.clone(), now);
            lines.push(self.deed(now, Deed::Went, &place, None));
        }

        self.record(files, !lines.is_empty(), &lines)?;
        Ok(self.told(files, place)?)
    }

    /// She makes a thing called `name`, of `kind`, where she is, at `now`:
    /// enough for `times` times when it is food or drink, once when none is
    /// given. It stays there. Kept from her words, a thing of that name, in
    /// any case, that is already there is the one they mean, and nothing is
    /// made.
    ///
    /// # Errors
    ///
    /// [`WorldError::Name`] for a name that is not one line of 1 to 128
    /// characters, [`WorldError::Times`] for a number of times a thing of
    /// `kind` is not enough for, [`WorldError::NoRoomForThing`] once her
    /// place holds the most it can, or the store's.
    pub fn make(
        &mut self,
        files: &mut dyn LeasedFiles,
        name: &str,
        kind: Kind,
        times: Option<u32>,
        now: &Timestamp,
    ) -> Result<Made, WorldError> {
        self.settle(files, now)?;

        let name = trimmed_name(name).ok_or(WorldError::Name)?;
        let enough = Enough::of(kind, times)?;
        let place = self.her_place().clone();
        let mut things = self.things_in(files, &place)?;

        if self.kept
            && let Some(there) = things.iter().find(|thing| same(&thing.name, name.as_str()))
        {
            return Ok(Made {
                place,
                thing: there.clone(),
            });
        }

        if things.len() >= MOST_THINGS {
            return Err(WorldError::NoRoomForThing { place: place.name });
        }

        let woke = self.woken(now);
        let thing = Thing {
            enough,
            ..Thing::new(name.as_str(), kind, self.hand(), now)
        };

        things.push(thing.clone());
        files.write_json(&place.file(), &json!({"things": things}))?;

        let made = self.deed(now, Deed::Made, &place, Some(&thing));

        self.record(files, woke.is_some(), &lines(woke, made))?;
        Ok(Made { place, thing })
    }

    /// She uses the thing called `thing` in any case, where she is, at
    /// `now`, which eases what it eases: one time of what runs out is taken,
    /// and the last takes the thing away. Her use stands, and then the
    /// plugin that put the thing, when the world has it, hears of it by its
    /// `used`: what it answers is the use's `then`.
    ///
    /// # Errors
    ///
    /// [`WorldError::NotHere`] when nothing there goes by that name, or the
    /// store's.
    pub fn use_thing(
        &mut self,
        files: &mut dyn LeasedFiles,
        thing: &str,
        now: &Timestamp,
    ) -> Result<Used, WorldError> {
        self.settle(files, now)?;

        let place = self.her_place().clone();
        let mut things = self.things_in(files, &place)?;
        let named = thing.trim();
        let Some(at) = things.iter().position(|thing| same(&thing.name, named)) else {
            return Err(WorldError::NotHere {
                thing: named.to_owned(),
                here: things.into_iter().map(|thing| thing.name).collect(),
            });
        };
        let woke = self.woken(now);
        let mut thing = things[at].clone();
        let deed = match &mut thing.enough {
            None => Deed::Used,
            Some(enough) => {
                enough.left = enough.left.saturating_sub(1);

                if enough.left == 0 {
                    things.remove(at);
                    Deed::Finished
                } else {
                    things[at].enough = Some(*enough);
                    Deed::Used
                }
            }
        };

        if thing.enough.is_some() {
            files.write_json(&place.file(), &json!({"things": things}))?;
        }

        let eased = self.ease(Relief::Used(thing.kind, &thing.name), now);
        let used = self.deed(now, deed, &place, Some(&thing));

        self.record(files, woke.is_some() || eased, &lines(woke, used))?;

        let then = self.heard(files, &place, &thing, now)?;

        Ok(Used { place, thing, then })
    }

    /// She says she starts doing `what` at `now`, in her words: it stands
    /// until she starts something else, goes to another place, or sleeps,
    /// and starting it eases what it eases.
    ///
    /// # Errors
    ///
    /// [`WorldError::Doing`] when `what` is not one line of 1 to 128
    /// characters, or the store's.
    pub fn start(
        &mut self,
        files: &mut dyn LeasedFiles,
        what: &str,
        now: &Timestamp,
    ) -> Result<(), WorldError> {
        self.settle(files, now)?;

        let what = trimmed_name(what).ok_or(WorldError::Doing)?;
        let woke = self.woken(now);

        self.her_mut().started(what.as_str(), now);
        self.ease(Relief::Started(what.as_str()), now);

        let started = Entry {
            doing: Some(what.as_str().to_owned()),
            ..self.deed(now, Deed::Started, self.her_place(), None)
        };

        Ok(self.record(files, true, &lines(woke, started))?)
    }

    /// She goes to sleep where she is, at `now`: what she was doing is
    /// over. Going to sleep while she is asleep changes nothing.
    ///
    /// # Errors
    ///
    /// The store's, when it fails.
    pub fn go_to_sleep(
        &mut self,
        files: &mut dyn LeasedFiles,
        now: &Timestamp,
    ) -> Result<(), StoreError> {
        self.settle(files, now)?;

        if !self.her_mut().fell_asleep(now) {
            return Ok(());
        }

        let line = self.deed(now, Deed::WentToSleep, self.her_place(), None);

        self.record(files, true, &[line])
    }

    /// Her needs as they stand at `now`, each named as her package names
    /// it: none when she has none.
    ///
    /// # Errors
    ///
    /// The store's, when it fails.
    pub fn needs(
        &mut self,
        files: &mut dyn LeasedFiles,
        now: &Timestamp,
    ) -> Result<Option<NeedsNow>, StoreError> {
        self.settle(files, now)?;

        Ok(self
            .her_needs
            .as_ref()
            .and_then(|package| self.her().needs_at(package, now)))
    }

    /// The person switches her needs on or off at `now`: while they are
    /// off, nothing moves them and nothing eases them, and switched on, they
    /// go on from where they stood.
    ///
    /// # Errors
    ///
    /// [`NeedsError::NoNeeds`] when she has none, or the store's.
    pub fn switch_needs(
        &mut self,
        files: &mut dyn LeasedFiles,
        on: bool,
        now: &Timestamp,
    ) -> Result<(), NeedsError> {
        self.settle(files, now)?;

        let changed = self.her_mut().switched(on, now)?;

        Ok(self.record(files, changed, &[])?)
    }

    /// The person sets the speed her need of id `need` grows at from `now`
    /// on, by the speed's id.
    ///
    /// # Errors
    ///
    /// [`NeedsError::NoNeeds`] when she has none, [`NeedsError::NoNeed`]
    /// when she has no need of that id, [`NeedsError::NoSpeed`] when no
    /// speed has `speed` for its id, or the store's.
    pub fn set_speed(
        &mut self,
        files: &mut dyn LeasedFiles,
        need: &str,
        speed: &str,
        now: &Timestamp,
    ) -> Result<(), NeedsError> {
        self.settle(files, now)?;
        self.her_mut().set_speed(need, speed, now)?;
        Ok(self.record(files, true, &[])?)
    }

    /// The person leaves `leaving` in the place of id `place`, at `now`. It
    /// is new to each character until she is told of it there.
    ///
    /// # Errors
    ///
    /// [`LeaveError::NoPlace`] for a place the world does not hold,
    /// [`LeaveError::NotLivingThere`] when it is for someone who does not
    /// live there, [`LeaveError::NoRoom`] for a place that holds the most
    /// it can, or the store's.
    pub fn leave(
        &mut self,
        files: &mut dyn LeasedFiles,
        place: &str,
        leaving: Leaving,
        now: &Timestamp,
    ) -> Result<Thing, LeaveError> {
        self.settle(files, now)?;

        let Some(place) = self
            .places
            .iter()
            .find(|held| held.id.as_str() == place)
            .cloned()
        else {
            return Err(LeaveError::NoPlace {
                place: place.to_owned(),
                world: self.name.clone(),
            });
        };
        let Leaving {
            name,
            kind,
            enough,
            for_whom,
            note,
            written,
        } = leaving;
        let for_whom = for_whom
            .map(|character| {
                self.characters
                    .iter()
                    .find(|(id, resident)| id.as_str() == character && resident.lives_there())
                    .map(|(id, _)| id.clone())
                    .ok_or_else(|| LeaveError::NotLivingThere {
                        character,
                        world: self.name.clone(),
                    })
            })
            .transpose()?;
        let mut things = self.things_in(files, &place)?;

        if things.len() >= MOST_THINGS {
            return Err(LeaveError::NoRoom { place: place.name });
        }

        let thing = Thing {
            enough,
            for_whom,
            note,
            written,
            ..Thing::new(name.as_str(), kind, Hand::Person, now)
        };

        things.push(thing.clone());
        files.write_json(&place.file(), &json!({"things": things}))?;

        let left = self.line(now, Hand::Person, Deed::Left, &place, Some(&thing));

        self.record(files, false, &[left])?;
        Ok(thing)
    }

    /// The person removes the thing of id `thing`, wherever it is and
    /// whoever it is from, at `now`.
    ///
    /// # Errors
    ///
    /// [`RemoveError::NoThing`] when no place of the world holds it, or the
    /// store's.
    pub fn remove(
        &mut self,
        files: &mut dyn LeasedFiles,
        thing: &str,
        now: &Timestamp,
    ) -> Result<(), RemoveError> {
        self.settle(files, now)?;

        for place in self.places.clone() {
            let mut things = self.things_in(files, &place)?;
            let Some(found) = things.iter().position(|held| held.id == thing) else {
                continue;
            };
            let removed = things.remove(found);

            files.write_json(&place.file(), &json!({"things": things}))?;

            let line = self.line(now, Hand::Person, Deed::Removed, &place, Some(&removed));

            self.record(files, false, &[line])?;
            return Ok(());
        }

        Err(RemoveError::NoThing {
            thing: thing.to_owned(),
            world: self.name.clone(),
        })
    }

    /// The person removes the place of id `place`, with what is in it, at
    /// `now`: one `package`, the world's while it is at hand, does not come
    /// with, which nobody living there is in. One who lives there no longer
    /// and was last there is kept at the world's first place. What is in it
    /// goes first, then the place, then the journal's line, so that a
    /// removal a crash cuts short leaves the place there and empty, to be
    /// removed again, and never keeps its things for a place of its name
    /// found later.
    ///
    /// # Errors
    ///
    /// [`RemovePlaceError::NoPlace`] for a place the world does not hold,
    /// [`RemovePlaceError::ComesWithWorld`] for one `package` comes with,
    /// [`RemovePlaceError::SomeoneThere`] while anyone living there is in
    /// it, or the store's.
    pub fn remove_place(
        &mut self,
        files: &mut dyn LeasedFiles,
        package: Option<&WorldDefinition>,
        place: &str,
        now: &Timestamp,
    ) -> Result<(), RemovePlaceError> {
        self.settle(files, now)?;

        let Some(index) = self
            .places
            .iter()
            .position(|held| held.id.as_str() == place)
        else {
            return Err(RemovePlaceError::NoPlace {
                place: place.to_owned(),
                world: self.name.clone(),
            });
        };
        let found = &self.places[index];

        if package.is_some_and(|package| package.has_place(&found.id)) {
            return Err(RemovePlaceError::ComesWithWorld {
                place: found.name.clone(),
            });
        }

        let there: Vec<Identifier> = self
            .characters
            .iter()
            .filter(|(_, resident)| resident.lives_there() && resident.place == found.id)
            .map(|(character, _)| character.clone())
            .collect();

        if !there.is_empty() {
            return Err(RemovePlaceError::SomeoneThere {
                place: found.name.clone(),
                there,
            });
        }

        files.remove(&found.file())?;

        let removed = self.places.remove(index);
        // She whom the world is read for is in another place, so one is left.
        let first = self.places[0].id.clone();

        for kept in self.characters.values_mut() {
            if kept.place == removed.id {
                kept.place = first.clone();
            }
        }

        let line = self.line(now, Hand::Person, Deed::Removed, &removed, None);

        Ok(self.record(files, true, &[line])?)
    }

    /// Everything a person sees of the world at `now`, with the person's
    /// words kept for its names, and for the names its journal keeps, while
    /// they are in `theirs`, the language the person chose, none for
    /// Automatic.
    ///
    /// # Errors
    ///
    /// The store's, when it fails.
    pub fn view(
        &mut self,
        files: &mut dyn LeasedFiles,
        theirs: Option<&LanguageTag>,
        now: &Timestamp,
    ) -> Result<View, StoreError> {
        self.settle(files, now)?;

        let theirs_kept = current(self.translated_into.as_ref(), theirs);
        let mut places = Vec::with_capacity(self.places.len());

        for mut place in self.places.clone() {
            let mut things = self.things_in(files, &place)?;

            if !theirs_kept {
                place.translation = None;

                for thing in &mut things {
                    thing.translation = None;
                }
            }

            places.push((place, things));
        }

        let mut journal = self.journal(files)?;

        for entry in &mut journal {
            if !current(entry.translated_into.as_ref(), theirs) {
                entry.place.translation = None;

                if let Some(thing) = &mut entry.thing {
                    thing.translation = None;
                }
            }
        }

        let said = Said::read(files)?;

        Ok(View {
            name: self.name.clone(),
            translation: self.translation.clone().filter(|_| theirs_kept),
            places,
            characters: self
                .characters
                .iter()
                .filter(|(_, resident)| resident.lives_there())
                .map(|(character, resident)| (character.clone(), resident.clone()))
                .collect(),
            journal,
            doing_translations: if theirs_kept {
                self.doing_translations.clone()
            } else {
                BTreeMap::new()
            },
            plugins: self
                .plugins
                .all
                .iter()
                .map(|plugin| PluginView {
                    plugin: Arc::clone(plugin),
                    added: self.plugins.added.contains(plugin.id()),
                    may_wake: !said.quiets(&self.her, plugin.id()),
                })
                .collect(),
        })
    }

    /// Keeps `translations`, the person's words for what of the world's
    /// they did not write, by the words each is for: with the world, and
    /// with each place and each thing from the world itself or a character's
    /// hand that goes by those words; for what a character is doing, or a
    /// line of the journal's newest says she started, in the world's table
    /// of them, which keeps no other; and that they are in `theirs`, the
    /// language the person chose, none for Automatic. Words kept in another
    /// language than `theirs` that `translations` do not give again are let
    /// go.
    ///
    /// # Errors
    ///
    /// The store's, when it fails.
    pub fn keep_translations(
        &mut self,
        files: &mut dyn LeasedFiles,
        translations: &BTreeMap<String, String>,
        theirs: Option<&LanguageTag>,
    ) -> Result<(), StoreError> {
        let current = current(self.translated_into.as_ref(), theirs);
        // The person's words for `name` from now on, where `held` were theirs
        // until now.
        let theirs_for = |name: &str, held: Option<&String>| {
            translations.get(name).or(held.filter(|_| current)).cloned()
        };
        let journal = self.journal(files)?;

        self.doing_translations = doings(&self.characters, &journal)
            .filter_map(|what| {
                let theirs = theirs_for(what, self.doing_translations.get(what))?;

                Some((what.to_owned(), theirs))
            })
            .collect();

        for index in 0..self.places.len() {
            let place = self.places[index].clone();
            let things = self.things_in(files, &place)?;
            let translated: Vec<Thing> = things
                .iter()
                .cloned()
                .map(|mut thing| {
                    if thing.from != Hand::Person {
                        thing.translation = theirs_for(&thing.name, thing.translation.as_ref());
                    }

                    thing
                })
                .collect();

            if translated != things {
                files.write_json(&place.file(), &json!({"things": translated}))?;
            }

            self.places[index].translation = theirs_for(&place.name, place.translation.as_ref());
        }

        self.translation = theirs_for(&self.name, self.translation.as_ref());
        self.translated_into = theirs.cloned();
        self.write(files)
    }

    /// The world `document` keeps, read forgivingly for `her`, whose
    /// package says `her_needs` of her needs: a place, or a character it
    /// keeps, that does not read is passed over and said, and so is a part
    /// of her body that does not. None when the document does not
    /// read, or no place of it does.
    fn kept(
        document: &Value,
        her: &Identifier,
        her_needs: Option<&NeedsDefinition>,
    ) -> Option<Self> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Kept {
            name: String,
            #[serde(default)]
            translation: Option<String>,
            places: Vec<Value>,
            #[serde(default)]
            characters: Map<String, Value>,
            #[serde(default)]
            doing_translations: BTreeMap<String, String>,
            #[serde(default)]
            translated_into: Option<LanguageTag>,
        }

        let kept = Kept::deserialize(document).ok()?;
        let mut passed_over = Vec::new();
        let mut places: Vec<Place> = Vec::with_capacity(kept.places.len());

        for entry in &kept.places {
            match Place::deserialize(entry) {
                Ok(place) if places.iter().all(|other| other.id != place.id) => places.push(place),
                Ok(place) => passed_over.push(format!(
                    "a second place \"{}\" in the world was passed over",
                    place.id
                )),
                Err(error) => passed_over.push(format!(
                    "a place in the world does not read, and was passed over: {error}"
                )),
            }
        }

        if places.is_empty() {
            return None;
        }

        let mut characters = BTreeMap::new();

        for (id, entry) in &kept.characters {
            let read = Identifier::new(id)
                .ok()
                .zip(Resident::read(id, entry, &mut passed_over))
                .filter(|(_, resident)| places.iter().any(|place| place.id == resident.place));

            match read {
                Some((id, resident)) => {
                    characters.insert(id, resident);
                }
                None => passed_over.push(format!(
                    "where \"{id}\" is in the world does not read, and was passed over"
                )),
            }
        }

        Some(Self {
            name: kept.name,
            translation: kept.translation,
            places,
            characters,
            doing_translations: kept.doing_translations,
            translated_into: kept.translated_into,
            passed_over,
            her: her.clone(),
            her_needs: her_needs.cloned(),
            happened_by_itself: false,
            kept: false,
            plugins: Plugins::default(),
            calendar: Calendar::THEIRS,
        })
    }

    /// The world `package` makes at `now`, for `her`, whose package says
    /// `her_needs` of her needs: its places in order, each with its things
    /// as things from the world itself, but a place whose things are kept
    /// already, which keeps them. Its own file is not written yet.
    fn made(
        files: &mut dyn LeasedFiles,
        package: &WorldDefinition,
        her: &Identifier,
        her_needs: Option<&NeedsDefinition>,
        now: &Timestamp,
    ) -> Result<Self, StoreError> {
        for place in &package.places {
            let file = things_file(&place.id);

            if files.read_json(&file)?.is_none() {
                let things: Vec<Thing> = place
                    .things
                    .iter()
                    .map(|thing| {
                        let kind = thing.kind.unwrap_or_default();

                        Thing {
                            icon: thing.icon.clone().unwrap_or_else(|| kind.icon().to_owned()),
                            tint: thing.tint.clone().unwrap_or_else(|| kind.tint().to_owned()),
                            ..Thing::new(thing.name.as_str(), kind, Hand::World, now)
                        }
                    })
                    .collect();

                files.write_json(&file, &json!({"things": things}))?;
            }
        }

        Ok(Self {
            name: package.name.as_str().to_owned(),
            translation: None,
            places: package.places().collect(),
            characters: BTreeMap::new(),
            doing_translations: BTreeMap::new(),
            translated_into: None,
            passed_over: Vec::new(),
            her: her.clone(),
            her_needs: her_needs.cloned(),
            happened_by_itself: false,
            kept: false,
            plugins: Plugins::default(),
            calendar: Calendar::THEIRS,
        })
    }

    /// Who lives there made to agree with `residents`, at `now`: each of
    /// them not kept yet arrives at the first place, each kept as living
    /// there no longer lives there again, then the world is brought up to
    /// `now`, its plugins run as [`LivingWorld::run`] runs them and
    /// everyone living there brought up to `now` after, and then everyone
    /// else lives there no longer. What happened by itself, a line each in
    /// the order of their instants, and whether anyone arrived, came back
    /// or left. The lines of one instant stand in the order they happened.
    fn live(
        &mut self,
        files: &mut dyn LeasedFiles,
        residents: &[Identifier],
        now: &Timestamp,
    ) -> Result<(Vec<Entry>, bool), StoreError> {
        let mut moved = false;

        for arriving in residents {
            if !self.characters.contains_key(arriving) {
                let first = self.places[0].id.clone();

                self.characters
                    .insert(arriving.clone(), Resident::new(first, now));
                moved = true;
            }
        }

        for (character, resident) in &mut self.characters {
            if residents.contains(character) {
                moved |= resident.returned(now);
            }
        }

        let mut lines = self.run(files, now)?;

        lines.extend(self.lived(now));
        lines.sort_by(|line, other| line.when.cmp(&other.when));

        for (character, resident) in &mut self.characters {
            if !residents.contains(character) {
                moved |= resident.moved_out(now);
            }
        }

        Ok((lines, moved))
    }

    /// Its plugins run until `now`: each that has not begun there begins,
    /// at `now`; then each ring of theirs that is due rings at its own
    /// time, soonest first, everyone living there brought up to that time
    /// first, and is let go whether its call succeeds or fails; at most 64
    /// of them, what is left waiting for the next read. A `began` that
    /// fails is called again at the next read. What happened, a line each.
    fn run(
        &mut self,
        files: &mut dyn LeasedFiles,
        now: &Timestamp,
    ) -> Result<Vec<Entry>, StoreError> {
        let plugins = self.plugins.all.clone();
        let mut lines = Vec::new();
        let mut kept = Vec::with_capacity(plugins.len());

        for plugin in &plugins {
            let held = match Kept::read(files, plugin.id())? {
                Some(held) => held,
                None if plugin.exports(BEGAN) => {
                    let call = |host: &Rc<Host>| plugin.call(BEGAN, host, &Value::Null).map(drop);

                    match self.act(files, plugin, BEGAN, Kept::default(), now, call)? {
                        Some(acted) => {
                            acted.kept.write(files, plugin.id())?;
                            lines.extend(acted.lines);
                            self.happened_by_itself = true;
                            acted.kept
                        }
                        None => Kept::default(),
                    }
                }
                None => Kept::default(),
            };

            kept.push(held);
        }

        for _ in 0..MOST_RUNG {
            let due = kept
                .iter()
                .enumerate()
                .filter_map(|(index, held)| Some((index, held.due(now)?.clone())))
                .min_by(|(_, ring), (_, other)| ring.at().cmp(other.at()));
            let Some((index, ring)) = due else {
                break;
            };
            let plugin = &plugins[index];

            lines.extend(self.lived(ring.at()));

            let argument = ring.shown();
            let call = |host: &Rc<Host>| plugin.call(RANG, host, &argument).map(drop);
            let acted = if plugin.exports(RANG) {
                self.act(files, plugin, RANG, kept[index].clone(), ring.at(), call)?
            } else {
                None
            };
            let mut after = match acted {
                Some(acted) => {
                    lines.extend(acted.lines);
                    self.happened_by_itself = true;
                    acted.kept
                }
                None => kept[index].clone(),
            };

            after.let_go(&ring);
            after.write(files, plugin.id())?;
            kept[index] = after;
        }

        Ok(lines)
    }

    /// What the plugin that put `thing`, which she used at `place` at
    /// `now`, answers her use, when the world has that plugin and it hears
    /// of a use: its `used` is called with her, by her id and the id of her
    /// place, and the thing as it is after her use, which is gone when none
    /// of it is left. Its line, when it answers one; a call that fails is
    /// said among what was passed over, and answers nothing.
    fn heard(
        &mut self,
        files: &mut dyn LeasedFiles,
        place: &Place,
        thing: &Thing,
        now: &Timestamp,
    ) -> Result<Option<String>, StoreError> {
        let Hand::Plugin(id) = &thing.from else {
            return Ok(None);
        };
        let Some(plugin) = self
            .plugins
            .all
            .iter()
            .find(|plugin| plugin.id() == id && plugin.exports(USED))
            .cloned()
        else {
            return Ok(None);
        };
        let kept = Kept::read(files, id)?.unwrap_or_default();
        let argument = json!({
            "her": {"id": self.her, "place": place.id},
            "thing": shown(place, thing),
        });
        let call = |host: &Rc<Host>| plugin.used(host, &argument);
        let Some(acted) = self.act(files, &plugin, USED, kept.clone(), now, call)? else {
            return Ok(None);
        };

        if acted.kept != kept {
            acted.kept.write(files, id)?;
        }

        self.record(files, false, &acted.lines)?;
        Ok(acted.answer)
    }

    /// Calls `plugin` at `at`, by `call`, on a copy of what it keeps,
    /// `kept`, and of the world's things when it puts things in her world:
    /// when the call succeeds and what the plugin keeps after it fits, the
    /// things it put and took are written where they are, and what it
    /// stored, set and cancelled is given back with its answer and the
    /// journal's lines of what it put and took, to be written. A call of
    /// `function` that fails, or that would keep more than the world holds,
    /// changes nothing, and is said among what was passed over.
    fn act<T>(
        &mut self,
        files: &mut dyn LeasedFiles,
        plugin: &Plugin,
        function: &str,
        kept: Kept,
        at: &Timestamp,
        call: impl FnOnce(&Rc<Host>) -> Result<T, String>,
    ) -> Result<Option<Acted<T>>, StoreError> {
        let host = self.host(files, plugin, kept, at, None)?;
        let called = call(&host).and_then(|answer| {
            let kept = host.kept();

            match kept.fits() {
                Ok(()) => Ok((answer, kept)),
                Err(problem) => Err(plugin.failed(
                    function,
                    &format!("it would keep more than the world holds: {problem}"),
                )),
            }
        });
        let (answer, kept) = match called {
            Ok(called) => called,
            Err(failure) => {
                self.passed_over.push(failure);
                return Ok(None);
            }
        };
        let Some(things) = host.things() else {
            return Ok(Some(Acted {
                answer,
                kept,
                lines: Vec::new(),
            }));
        };
        let mut touched: Vec<usize> = things.done.iter().map(|(_, index, _)| *index).collect();

        touched.sort_unstable();
        touched.dedup();

        for index in touched {
            let (place, held) = &things.places[index];

            files.write_json(&place.file(), &json!({"things": held}))?;
        }

        let hand = Hand::Plugin(plugin.id().clone());
        let lines = things
            .done
            .iter()
            .map(|(deed, index, thing)| {
                self.line(
                    at,
                    hand.clone(),
                    *deed,
                    &things.places[*index].0,
                    Some(thing),
                )
            })
            .collect();

        Ok(Some(Acted {
            answer,
            kept,
            lines,
        }))
    }

    /// The `world` a call of `plugin` at `at` reaches: `kept`, what it
    /// keeps, the time, those living there, and the world's things when it
    /// puts things in her world; `only_reads`, why the call changes none of
    /// it, when it does not.
    fn host(
        &mut self,
        files: &dyn LeasedFiles,
        plugin: &Plugin,
        kept: Kept,
        at: &Timestamp,
        only_reads: Option<&'static str>,
    ) -> Result<Rc<Host>, StoreError> {
        let things = if plugin.puts_things() {
            let mut places = Vec::with_capacity(self.places.len());

            for place in self.places.clone() {
                let things = self.things_in(files, &place)?;

                places.push((place, things));
            }

            Some(Things {
                world: self.name.clone(),
                plugin: plugin.id().clone(),
                at: at.clone(),
                places,
                done: Vec::new(),
            })
        } else {
            None
        };
        let living = self
            .characters
            .iter()
            .filter(|(_, resident)| resident.lives_there())
            .map(|(character, _)| character.clone())
            .collect();
        let now = Now::new(at.clone(), WallClock::new(where_they_are(), self.calendar));

        Ok(Host::new(now, only_reads, kept, living, things))
    }

    /// Everyone living there brought up to `now`: what happened to each by
    /// itself since is written, the world's own file once and then the
    /// journal's lines. Nothing is written when nothing happened.
    fn settle(&mut self, files: &mut dyn LeasedFiles, now: &Timestamp) -> Result<(), StoreError> {
        let lines = self.lived(now);

        if lines.is_empty() {
            return Ok(());
        }

        self.record(files, true, &lines)
    }

    /// What happened by itself to each character living there until `now`,
    /// worked through, a line each, in the order of their instants; the
    /// world then says that something did.
    fn lived(&mut self, now: &Timestamp) -> Vec<Entry> {
        let mut happened: Vec<(Timestamp, Identifier, Deed)> = Vec::new();
        let living = self
            .characters
            .iter_mut()
            .filter(|(_, resident)| resident.lives_there());

        for (character, resident) in living {
            happened.extend(
                resident
                    .lived_until(now)
                    .into_iter()
                    .map(|(at, deed)| (at, character.clone(), deed)),
            );
        }

        self.happened_by_itself |= !happened.is_empty();
        happened.sort_by(|one, other| one.0.cmp(&other.0));
        happened
            .into_iter()
            .map(|(at, character, deed)| {
                let place = self.place_of(&character);

                self.line(&at, Hand::Character(character.clone()), deed, place, None)
            })
            .collect()
    }

    /// She wakes at `now` when she is asleep, as whatever she does in her
    /// world wakes her first: the line that says so, none when she was
    /// awake.
    fn woken(&mut self, now: &Timestamp) -> Option<Entry> {
        let woke = self.her_mut().woke(now);

        woke.then(|| self.deed(now, Deed::WokeUp, self.her_place(), None))
    }

    /// Her needs eased at `now` by `relief`, as her package says of them.
    /// Whether any were.
    fn ease(&mut self, relief: Relief<'_>, now: &Timestamp) -> bool {
        let package = self.her_needs.as_ref();

        self.characters
            .get_mut(&self.her)
            .is_some_and(|her| her.eased(relief, package, now))
    }

    fn her_mut(&mut self) -> &mut Resident {
        self.characters
            .get_mut(&self.her)
            .expect("she lives in the world read for her")
    }

    /// Her hand, as her deeds are hers.
    fn hand(&self) -> Hand {
        Hand::Character(self.her.clone())
    }

    /// The line that says she did `what` at `place`, at `when`, to `thing`
    /// when it was done to one, as [`LivingWorld::line`] writes it, and
    /// whether it is kept from her words.
    fn deed(&self, when: &Timestamp, what: Deed, place: &Place, thing: Option<&Thing>) -> Entry {
        Entry {
            kept: self.kept,
            ..self.line(when, self.hand(), what, place, thing)
        }
    }

    fn her_place(&self) -> &Place {
        self.place_of(&self.her)
    }

    /// The place `character`, who lives there, is in.
    fn place_of(&self, character: &Identifier) -> &Place {
        let place = &self.characters[character].place;

        self.places
            .iter()
            .find(|held| held.id == *place)
            .expect("a character lives at one of the world's places")
    }

    /// Writes the world's own file when `changed`, then appends `lines` to
    /// its journal in their order.
    fn record(
        &self,
        files: &mut dyn LeasedFiles,
        changed: bool,
        lines: &[Entry],
    ) -> Result<(), StoreError> {
        if changed {
            self.write(files)?;
        }

        lines
            .iter()
            .try_for_each(|line| files.append_jsonl(JOURNAL, &json!(line)))
    }

    /// Replaces the world's own file with what it now is.
    fn write(&self, files: &mut dyn LeasedFiles) -> Result<(), StoreError> {
        files.write_json(
            WORLD,
            &json!(Document {
                name: &self.name,
                translation: self.translation.as_deref(),
                places: &self.places,
                characters: &self.characters,
                doing_translations: &self.doing_translations,
                translated_into: self.translated_into.as_ref(),
            }),
        )
    }

    /// `place`, where she is, with what is in it and the world's other
    /// places, as she is told of it: each thing as it stood before, and
    /// what was new to her there seen by her from now on, unless what she
    /// does is kept from her words, which tells her nothing.
    fn told(&mut self, files: &mut dyn LeasedFiles, place: Place) -> Result<Here, StoreError> {
        let things = self.things_in(files, &place)?;
        let her = self.her.clone();

        if !self.kept && things.iter().any(|thing| thing.is_new_to(&her)) {
            let seen: Vec<Thing> = things
                .iter()
                .cloned()
                .map(|mut thing| {
                    if thing.is_new_to(&her) {
                        thing.seen.push(her.clone());
                    }

                    thing
                })
                .collect();

            files.write_json(&place.file(), &json!({"things": seen}))?;
        }

        let others = self
            .places
            .iter()
            .filter(|other| other.id != place.id)
            .cloned()
            .collect();
        let with_her = self
            .characters
            .iter()
            .filter(|(character, resident)| {
                **character != her && resident.lives_there() && resident.place == place.id
            })
            .map(|(character, _)| character.clone())
            .collect();

        Ok(Here {
            place,
            things,
            others,
            with_her,
        })
    }

    /// The line that says `who` did `what` at `place`, at `when`, to `thing`
    /// when it was done to one, each by its id and its name now, with the
    /// person's form of that name beside it when it has one, and the
    /// language the person's words it keeps are in.
    fn line(
        &self,
        when: &Timestamp,
        who: Hand,
        what: Deed,
        place: &Place,
        thing: Option<&Thing>,
    ) -> Entry {
        let place = Named {
            id: place.id.to_string(),
            name: place.name.clone(),
            written: None,
            translation: place.translation.clone(),
        };
        let thing = thing.map(|thing| Named {
            id: thing.id.clone(),
            name: thing.name.clone(),
            written: thing.written.name.clone(),
            translation: thing.translation.clone(),
        });
        let translated = iter::once(&place)
            .chain(&thing)
            .any(|named| named.translation.is_some());

        Entry {
            when: when.clone(),
            who,
            what,
            place,
            thing,
            doing: None,
            translated_into: self.translated_into.clone().filter(|_| translated),
            kept: false,
        }
    }

    /// What is in `place`, read forgivingly: a thing that does not read is
    /// passed over and said.
    fn things_in(
        &mut self,
        files: &dyn LeasedFiles,
        place: &Place,
    ) -> Result<Vec<Thing>, StoreError> {
        let Some(document) = files.read_json(&place.file())? else {
            return Ok(Vec::new());
        };
        let Some(entries) = document.get("things").and_then(Value::as_array) else {
            self.passed_over.push(format!(
                "what is in {} does not read, and was passed over",
                place.name
            ));
            return Ok(Vec::new());
        };

        Ok(entries
            .iter()
            .filter_map(|entry| match Thing::deserialize(entry) {
                Ok(thing) => Some(thing),
                Err(error) => {
                    self.passed_over.push(format!(
                        "a thing in {} does not read, and was passed over: {error}",
                        place.name
                    ));
                    None
                }
            })
            .collect())
    }

    /// The journal's newest lines, as many as a person sees, newest first:
    /// a line that does not read is passed over and said.
    fn journal(&mut self, files: &dyn LeasedFiles) -> Result<Vec<Entry>, StoreError> {
        let lines = files.read_jsonl(JOURNAL)?;

        Ok(lines
            .iter()
            .rev()
            .take(NEWEST_LINES)
            .filter_map(|line| match Entry::deserialize(line) {
                Ok(entry) => Some(entry),
                Err(error) => {
                    self.passed_over.push(format!(
                        "a line of the journal does not read, and was passed over: {error}"
                    ));
                    None
                }
            })
            .collect())
    }

    /// A place of the world's new to it, called `name` as she wrote it, with
    /// an id the world makes and the plainest look.
    fn found(&mut self, name: &str) -> Result<Place, WorldError> {
        let name = trimmed_name(name).ok_or(WorldError::Name)?;

        if self.places.len() >= MOST_PLACES {
            return Err(WorldError::NoRoomForPlace);
        }

        let place = Place {
            id: self.new_place_id(name.as_str()),
            name: name.as_str().to_owned(),
            icon: PLAIN_ICON.to_owned(),
            tint: PLAIN_TINT.to_owned(),
            translation: None,
        };

        self.places.push(place.clone());
        Ok(place)
    }

    /// The id of a new place called `name`: its letters and digits in
    /// lowercase, a hyphen for each run of anything else, after `place`
    /// when no letter comes first, and a number after it while another
    /// place has it.
    fn new_place_id(&self, name: &str) -> Identifier {
        let mut words = String::new();

        for character in name.chars() {
            if character.is_ascii_alphanumeric() {
                words.push(character.to_ascii_lowercase());
            } else if !words.is_empty() && !words.ends_with('-') {
                words.push('-');
            }
        }

        words.truncate(64);

        let words = words.trim_end_matches('-');
        let base = match words.chars().next() {
            Some(first) if first.is_ascii_lowercase() => words.to_owned(),
            Some(_) => format!("place-{words}"),
            None => "place".to_owned(),
        };
        let taken = |id: &str| self.places.iter().any(|place| place.id.as_str() == id);
        let id = (1..=MOST_PLACES)
            .map(|number| match number {
                1 => base.clone(),
                _ => format!("{base}-{number}"),
            })
            .find(|id| !taken(id))
            .expect("a world with room for a place has fewer places than it holds");

        Identifier::new(&id).expect("lowercase letters, digits and hyphens after a letter")
    }
}

/// The line she woke on, when she did, and then `line`.
fn lines(woke: Option<Entry>, line: Entry) -> Vec<Entry> {
    woke.into_iter().chain([line]).collect()
}

/// What each of `characters` is doing, then what each of `lines` says she
/// started, in her words.
fn doings<'a>(
    characters: &'a BTreeMap<Identifier, Resident>,
    lines: &'a [Entry],
) -> impl Iterator<Item = &'a str> {
    characters
        .values()
        .filter_map(|resident| resident.doing.as_ref())
        .map(|doing| doing.what.as_str())
        .chain(lines.iter().filter_map(|line| line.doing.as_deref()))
}

/// The document that keeps the things in the place of id `place`.
fn things_file(place: &Identifier) -> String {
    format!("places/{place}.json")
}

/// A thing at `place` as a call of a plugin's meets it: the id of its
/// place, its name, its kind and, when it runs out, how many times are
/// left of it.
fn shown(place: &Place, thing: &Thing) -> Value {
    let mut shown = json!({"place": place.id, "name": thing.name, "kind": thing.kind.name()});

    if let Some(enough) = thing.enough {
        shown["left"] = json!(enough.left);
    }

    shown
}

/// Whether `text` and `other` are one name in any case.
fn same(text: &str, other: &str) -> bool {
    text.to_lowercase() == other.to_lowercase()
}

/// `text` as a name, its ends trimmed: none unless one line of 1 to 128
/// characters is left.
fn trimmed_name(text: &str) -> Option<SpeakerName> {
    SpeakerName::new(text.trim()).ok()
}

/// Whether words kept for the person while their setting said `kept`, the
/// language they chose, none for Automatic, are theirs while it says
/// `theirs`: on Automatic, whatever was kept is.
fn current(kept: Option<&LanguageTag>, theirs: Option<&LanguageTag>) -> bool {
    theirs.is_none_or(|theirs| {
        kept.is_some_and(|kept| kept.as_str().eq_ignore_ascii_case(theirs.as_str()))
    })
}

/// A note as it is kept, its line endings `\n` and its ends trimmed;
/// refused when nothing is left or it is longer than a note may be.
fn written(note: &str) -> Result<String, LeaveError> {
    VisibleText::normalize(note)
        .ok()
        .map(|note| note.as_str().to_owned())
        .filter(|note| note.chars().count() <= MOST_NOTE)
        .ok_or(LeaveError::Note)
}

#[cfg(test)]
mod tests {
    use crate::body::{Doing, Sleep};

    use super::*;

    /// A world's files, in memory: each document a value, each log its
    /// lines, and each text file its text.
    #[derive(Debug, Default)]
    struct Files {
        documents: BTreeMap<String, Value>,
        logs: BTreeMap<String, Vec<Value>>,
        texts: BTreeMap<String, String>,
    }

    impl LeasedFiles for Files {
        fn read_json(&self, path: &str) -> Result<Option<Value>, StoreError> {
            Ok(self.documents.get(path).cloned())
        }

        fn read_jsonl(&self, path: &str) -> Result<Vec<Value>, StoreError> {
            Ok(self.logs.get(path).cloned().unwrap_or_default())
        }

        fn count_jsonl(&self, path: &str) -> Result<u64, StoreError> {
            Ok(self.logs.get(path).map_or(0, |lines| lines.len() as u64))
        }

        fn read_text(&self, path: &str) -> Result<Option<String>, StoreError> {
            Ok(self.texts.get(path).cloned())
        }

        fn write_json(&mut self, path: &str, value: &Value) -> Result<(), StoreError> {
            self.documents.insert(path.to_owned(), value.clone());
            Ok(())
        }

        fn append_jsonl(&mut self, path: &str, value: &Value) -> Result<(), StoreError> {
            self.logs
                .entry(path.to_owned())
                .or_default()
                .push(value.clone());
            Ok(())
        }

        fn write_text(&mut self, _: &str, _: &str) -> Result<(), StoreError> {
            unreachable!("only the person adds a plugin's file")
        }

        fn remove(&mut self, _: &str) -> Result<(), StoreError> {
            unreachable!("nothing of a world is removed")
        }
    }

    fn port() -> WorldDefinition {
        WorldDefinition::from_value(&json!({
            "id": "the-port",
            "name": "The Port",
            "places": [
                {"id": "flat", "name": "The Flat", "icon": "bed", "tint": "indigo", "things": [
                    {"name": "Teapot", "kind": "drink"},
                    {"name": "Bike"},
                ]},
                {"id": "studio", "name": "The Studio", "things": [{"name": "Proofs"}]},
            ],
        }))
        .unwrap()
    }

    fn mira() -> Identifier {
        Identifier::new("mira").unwrap()
    }

    fn juno() -> Identifier {
        Identifier::new("juno").unwrap()
    }

    /// Mira and Juno, who both live in the port.
    fn both() -> [Identifier; 2] {
        [mira(), juno()]
    }

    /// The port as its files keep it, read for Mira at `now`, whose package
    /// says she has no needs.
    fn hers(files: &mut Files, now: &Timestamp) -> LivingWorld {
        LivingWorld::read(files, Some(&port()), &mira(), None, &both(), now).unwrap()
    }

    /// What a package says of her needs, as it writes it.
    fn needs(written: &Value) -> NeedsDefinition {
        NeedsDefinition::from_value(written).unwrap()
    }

    /// A sweet tooth of her own, as her package writes it, which grows full
    /// in `hours` waking hours and is eased by cake.
    fn sweet_tooth(hours: u32) -> Value {
        json!({
            "id": "sweet-tooth",
            "name": "Sweet Tooth",
            "grows": "Craves Sweets",
            "hours": hours,
            "feels": [
                "You would like something sweet.",
                "You want something sweet.",
                "You are craving something sweet.",
            ],
            "easedBy": ["cake"],
        })
    }

    /// The strength of each of her needs at `now`, in their order.
    fn strengths(world: &mut LivingWorld, files: &mut Files, now: &Timestamp) -> Vec<u32> {
        world
            .needs(files, now)
            .unwrap()
            .unwrap()
            .needs
            .into_iter()
            .map(|need| need.strength)
            .collect()
    }

    /// What the person leaves, as they wrote it.
    fn leaving(name: &str, kind: &str, note: Option<&str>) -> Leaving {
        Leaving::new(name, kind, note, None).unwrap()
    }

    fn tag(tag: &str) -> LanguageTag {
        LanguageTag::parse(tag).unwrap()
    }

    fn at(moment: &str) -> Timestamp {
        Timestamp::new(moment).unwrap()
    }

    fn morning() -> Timestamp {
        at("2026-11-26T09:00:00.000Z")
    }

    /// The names of what is where she is.
    fn names(here: &Here) -> Vec<&str> {
        here.things.iter().map(Thing::name).collect()
    }

    /// A plugin of the world's, of id `id`, called "The `id`", whose
    /// manifest says `things` of whether it puts things in her world, made
    /// from its `script`.
    fn plugin(id: &str, things: bool, script: &str) -> Arc<Plugin> {
        Plugin::made(&format!(
            "export const manifest = {{format: 'project02.world-plugin.v1', id: '{id}', name: \
             'The {id}', summary: 'A plugin.', version: '1.0.0', icon: 'cloud', tint: 'blue', \
             things: {things}}};
             {script}"
        ))
        .unwrap()
    }

    /// The journal's lines from the `from`th on, each as when it was, whose
    /// deed, what happened and the name of the thing it was done to.
    fn deeds(files: &Files, from: usize) -> Vec<(String, Value, String, Option<String>)> {
        files.logs[JOURNAL][from..]
            .iter()
            .map(|line| {
                (
                    line["when"].as_str().unwrap().to_owned(),
                    line["who"].clone(),
                    line["what"].as_str().unwrap().to_owned(),
                    line["thing"]["name"].as_str().map(str::to_owned),
                )
            })
            .collect()
    }

    fn journal(files: &Files) -> Vec<(String, String, Option<String>)> {
        files.logs[JOURNAL]
            .iter()
            .map(|line| {
                (
                    line["what"].as_str().unwrap().to_owned(),
                    line["place"]["id"].as_str().unwrap().to_owned(),
                    line["thing"]["name"].as_str().map(str::to_owned),
                )
            })
            .collect()
    }

    #[test]
    fn a_world_is_made_once_from_its_package_and_then_stands_by_itself_with_no_package_at_hand() {
        let mut files = Files::default();
        let mut world = hers(&mut files, &morning());
        let here = world.here(&mut files, &morning()).unwrap();

        assert_eq!(
            files.documents[WORLD],
            json!({
                "name": "The Port",
                "places": [
                    {"id": "flat", "name": "The Flat", "icon": "bed", "tint": "indigo"},
                    {"id": "studio", "name": "The Studio", "icon": "grid", "tint": "gray"},
                ],
                "characters": {
                    "juno": {"place": "flat", "since": "2026-11-26T09:00:00.000Z"},
                    "mira": {"place": "flat", "since": "2026-11-26T09:00:00.000Z"},
                },
            })
        );
        assert_eq!(names(&here), ["Teapot", "Bike"]);
        assert_eq!(
            files.documents["places/flat.json"]["things"],
            json!([
                {
                    "id": here.things[0].id,
                    "name": "Teapot",
                    "icon": "cup",
                    "tint": "brown",
                    "kind": "drink",
                    "from": "world",
                    "came": "2026-11-26T09:00:00.000Z",
                },
                {
                    "id": here.things[1].id,
                    "name": "Bike",
                    "icon": "grid",
                    "tint": "gray",
                    "kind": "other",
                    "from": "world",
                    "came": "2026-11-26T09:00:00.000Z",
                },
            ])
        );
        assert_eq!(
            here.others.iter().map(Place::name).collect::<Vec<_>>(),
            ["The Studio"]
        );
        assert_ne!(here.things[0].id, here.things[1].id);

        let kept = files.documents.clone();
        let mut again = LivingWorld::read(
            &mut files,
            None,
            &mira(),
            None,
            &both(),
            &at("2026-11-27T09:00:00.000Z"),
        )
        .unwrap();

        assert_eq!(again.here(&mut files, &morning()).unwrap(), here);
        assert_eq!(files.documents, kept);
        assert_eq!(again.passed_over(), [] as [String; 0]);
    }

    #[test]
    fn she_goes_and_uses_by_id_or_name_in_any_case_and_a_name_the_world_lacks_is_somewhere_new() {
        let mut files = Files::default();
        let mut world = hers(&mut files, &morning());
        let went = |world: &mut LivingWorld, files: &mut Files, place: &str| {
            world.go(files, place, &morning()).unwrap().place
        };

        assert_eq!(
            went(&mut world, &mut files, "STUDIO").id().as_str(),
            "studio"
        );
        assert_eq!(
            went(&mut world, &mut files, "the flat").id().as_str(),
            "flat"
        );
        assert_eq!(
            went(&mut world, &mut files, "the flat").id().as_str(),
            "flat"
        );

        let harbour = went(&mut world, &mut files, "  The Harbour, by the sea ");

        assert_eq!(
            serde_json::to_value(&harbour).unwrap(),
            json!({"id": "the-harbour-by-the-sea", "name": "The Harbour, by the sea", "icon": "grid", "tint": "gray"})
        );
        assert_eq!(
            went(&mut world, &mut files, "the harbour, BY THE SEA"),
            harbour
        );
        assert_eq!(
            went(&mut world, &mut files, "Harbour!").id().as_str(),
            "harbour"
        );
        assert_eq!(
            went(&mut world, &mut files, "4th Street").id().as_str(),
            "place-4th-street"
        );
        assert_eq!(went(&mut world, &mut files, "海辺").id().as_str(), "place");
        assert_eq!(went(&mut world, &mut files, "海").id().as_str(), "place-2");
        assert_eq!(went(&mut world, &mut files, "flat").id().as_str(), "flat");
        assert_eq!(
            world
                .use_thing(&mut files, "TEAPOT", &morning())
                .unwrap()
                .thing
                .name(),
            "Teapot"
        );
        assert_eq!(
            journal(&files),
            [
                ("went", "studio", None),
                ("went", "flat", None),
                ("went", "the-harbour-by-the-sea", None),
                ("went", "harbour", None),
                ("went", "place-4th-street", None),
                ("went", "place", None),
                ("went", "place-2", None),
                ("went", "flat", None),
                ("used", "flat", Some("Teapot")),
            ]
            .map(|(what, place, thing)| (
                what.to_owned(),
                place.to_owned(),
                thing.map(str::to_owned)
            ))
        );
        assert_eq!(hers(&mut files, &morning()).places.len(), 7);
    }

    #[test]
    fn she_makes_a_thing_of_a_kind_where_she_is_and_what_is_not_there_she_cannot_use() {
        let mut files = Files::default();
        let mut world = hers(&mut files, &morning());
        let gift = Kind::named("gift").unwrap();
        let made = world
            .make(&mut files, " Paper crane ", gift, None, &morning())
            .unwrap();

        assert_eq!(
            (made.place.id().as_str(), made.thing.name()),
            ("flat", "Paper crane")
        );
        assert_eq!(
            files.documents["places/flat.json"]["things"][2],
            json!({
                "id": made.thing.id,
                "name": "Paper crane",
                "icon": "gift",
                "tint": "pink",
                "kind": "gift",
                "from": {"character": "mira"},
                "came": "2026-11-26T09:00:00.000Z",
            })
        );

        let Err(WorldError::NotHere { thing, here }) =
            world.use_thing(&mut files, "Spoon", &morning())
        else {
            panic!("there is no spoon");
        };

        assert_eq!(
            (thing.as_str(), here),
            (
                "Spoon",
                vec![
                    "Teapot".to_owned(),
                    "Bike".to_owned(),
                    "Paper crane".to_owned()
                ]
            )
        );
        assert_eq!(
            world
                .use_thing(&mut files, "paper CRANE", &morning())
                .unwrap()
                .thing,
            made.thing
        );
        assert_eq!(
            files.logs[JOURNAL],
            [
                json!({
                    "when": "2026-11-26T09:00:00.000Z",
                    "who": {"character": "mira"},
                    "what": "made",
                    "place": {"id": "flat", "name": "The Flat"},
                    "thing": {"id": made.thing.id, "name": "Paper crane"},
                }),
                json!({
                    "when": "2026-11-26T09:00:00.000Z",
                    "who": {"character": "mira"},
                    "what": "used",
                    "place": {"id": "flat", "name": "The Flat"},
                    "thing": {"id": made.thing.id, "name": "Paper crane"},
                }),
            ]
        );
    }

    #[test]
    fn what_runs_out_is_gone_once_used_as_many_times_as_it_is_enough_for() {
        let mut files = Files::default();
        let mut world = hers(&mut files, &morning());
        let (food, drink, gift) = (
            Kind::named("food").unwrap(),
            Kind::named("drink").unwrap(),
            Kind::named("gift").unwrap(),
        );
        let bread = world
            .leave(
                &mut files,
                "flat",
                leaving("Bread", "food", None).enough_for(2).unwrap(),
                &morning(),
            )
            .unwrap();
        // What is left of what she used, as her use leaves it.
        let used = |world: &mut LivingWorld, files: &mut Files, thing: &str| {
            world
                .use_thing(files, thing, &morning())
                .map(|used| used.thing.enough())
        };

        assert_eq!(
            (bread.kind(), bread.enough()),
            (food, Some(Enough { left: 2, of: 2 }))
        );
        assert_eq!(
            used(&mut world, &mut files, "Bread").unwrap(),
            Some(Enough { left: 1, of: 2 })
        );
        assert_eq!(
            used(&mut world, &mut files, "Bread").unwrap(),
            Some(Enough { left: 0, of: 2 })
        );
        assert!(matches!(
            used(&mut world, &mut files, "Bread"),
            Err(WorldError::NotHere { .. })
        ));

        let tea = world
            .make(&mut files, "Tea", drink, None, &morning())
            .unwrap();

        assert_eq!(tea.thing.enough(), Some(Enough { left: 1, of: 1 }));
        assert_eq!(
            used(&mut world, &mut files, "Tea").unwrap(),
            Some(Enough { left: 0, of: 1 })
        );
        assert_eq!(
            world
                .make(&mut files, "Soup", food, Some(12), &morning())
                .unwrap()
                .thing
                .enough(),
            Some(Enough { left: 12, of: 12 })
        );

        for _ in 0..2 {
            assert_eq!(used(&mut world, &mut files, "Teapot").unwrap(), None);
        }

        for (kind, times, refusal) in [
            (
                gift,
                1,
                "only food and drink are enough for a number of times",
            ),
            (food, 0, "a thing is enough for 1 to 12 times"),
            (drink, 13, "a thing is enough for 1 to 12 times"),
        ] {
            assert_eq!(
                world
                    .make(&mut files, "Bun", kind, Some(times), &morning())
                    .unwrap_err()
                    .to_string(),
                refusal
            );
            assert_eq!(
                leaving("Bun", kind.name(), None)
                    .enough_for(times)
                    .unwrap_err()
                    .to_string(),
                refusal
            );
        }

        assert_eq!(
            names(&world.here(&mut files, &morning()).unwrap()),
            ["Teapot", "Bike", "Soup"]
        );
        assert_eq!(
            journal(&files)
                .into_iter()
                .map(|(what, _, thing)| format!("{what} {}", thing.unwrap_or_default()))
                .collect::<Vec<_>>(),
            [
                "left Bread",
                "used Bread",
                "finished Bread",
                "made Tea",
                "finished Tea",
                "made Soup",
                "used Teapot",
                "used Teapot",
            ]
        );
    }

    #[test]
    fn a_world_holds_64_places_and_a_place_64_things_and_a_name_or_a_doing_is_one_line_of_128_at_most()
     {
        let mut files = Files::default();
        let mut world = hers(&mut files, &morning());
        let other = Kind::OTHER;

        for name in ["", "   ", "Two\nlines", &"x".repeat(129)] {
            assert!(matches!(
                world.go(&mut files, name, &morning()),
                Err(WorldError::Name)
            ));
            assert!(matches!(
                world.make(&mut files, name, other, None, &morning()),
                Err(WorldError::Name)
            ));
            assert!(matches!(
                world.start(&mut files, name, &morning()),
                Err(WorldError::Doing)
            ));
            assert!(matches!(
                Leaving::new(name, "gift", None, None),
                Err(LeaveError::Name)
            ));
        }

        for place in 2..64 {
            world
                .go(&mut files, &format!("Place {place}"), &morning())
                .unwrap();
        }

        assert!(matches!(
            world.go(&mut files, "One more", &morning()),
            Err(WorldError::NoRoomForPlace)
        ));
        world.go(&mut files, "flat", &morning()).unwrap();

        for thing in 2..64 {
            world
                .make(&mut files, &"y".repeat(128), other, None, &morning())
                .unwrap_or_else(|error| panic!("{thing}: {error}"));
        }

        let Err(full) = world.make(&mut files, "One more", other, None, &morning()) else {
            panic!("the flat is full");
        };
        let Err(left) = world.leave(
            &mut files,
            "flat",
            leaving("One more", "gift", None),
            &morning(),
        ) else {
            panic!("the flat is full for the person too");
        };

        assert_eq!(
            [full.to_string(), left.to_string()],
            ["The Flat has room for no more things: it holds 64"; 2]
        );
    }

    #[test]
    fn what_does_not_read_is_passed_over_and_said_and_the_rest_of_the_world_works() {
        let mut files = Files::default();
        let mut world = hers(&mut files, &morning());
        let made = world
            .make(&mut files, "Toast", Kind::OTHER, None, &morning())
            .unwrap();

        world.go(&mut files, "studio", &morning()).unwrap();
        files.documents.get_mut("places/flat.json").unwrap()["things"][0] = json!({"name": 3});

        let kept = files.documents.get_mut(WORLD).unwrap();

        kept["characters"]["mira"]["place"] = json!("gone");
        kept["characters"]["juno"] = json!({
            "place": "studio",
            "since": "2026-11-26T08:00:00.000Z",
            "doing": {"what": "", "since": "2026-11-26T08:30:00.000Z"},
            "sleep": {"asleep": "no"},
            "needs": {
                "on": true,
                "asOf": "2026-11-26T08:00:00.000Z",
                "levels": {
                    "hunger": {"strength": 100_001, "ratio": 100},
                    "tiredness": {"strength": 5_000, "ratio": 100},
                },
            },
        });
        kept["places"].as_array_mut().unwrap().push(
            json!({"id": "studio", "name": "Another Studio", "icon": "grid", "tint": "gray"}),
        );

        let mut world = hers(&mut files, &morning());
        let here = world.here(&mut files, &morning()).unwrap();

        assert_eq!(names(&here), ["Bike", "Toast"]);
        assert_eq!(
            world.passed_over(),
            [
                "a second place \"studio\" in the world was passed over",
                "what \"juno\" is doing in the world does not read, and was passed over",
                "whether \"juno\" sleeps in the world does not read, and was passed over",
                "the need \"hunger\" of \"juno\" in the world does not read, and was passed over",
                "where \"mira\" is in the world does not read, and was passed over",
                "a thing in The Flat does not read, and was passed over: invalid type: integer `3`, \
                 expected a string",
            ]
        );
        assert_eq!(
            files.documents[WORLD]["characters"]["juno"],
            json!({
                "place": "studio",
                "since": "2026-11-26T08:00:00.000Z",
                "needs": {
                    "on": true,
                    "asOf": "2026-11-26T08:00:00.000Z",
                    "levels": {"tiredness": {"strength": 5_000, "ratio": 100}},
                },
            }),
            "she keeps where she is and the rest of her body"
        );

        files
            .documents
            .insert(WORLD.to_owned(), json!({"places": "none"}));

        let mut remade = hers(&mut files, &morning());

        assert_eq!(remade.passed_over(), [UNREAD_WORLD]);
        assert_eq!(
            remade
                .here(&mut files, &morning())
                .unwrap()
                .things
                .last()
                .map(Thing::name),
            Some(made.thing.name())
        );
    }

    #[test]
    fn a_thing_the_person_leaves_is_new_to_each_character_until_she_is_told_of_it_where_it_is() {
        let mut files = Files::default();
        let juno = juno();
        let read_for_juno = |files: &mut Files| {
            LivingWorld::read(files, Some(&port()), &juno, None, &both(), &morning()).unwrap()
        };

        read_for_juno(&mut files);

        let mut world = hers(&mut files, &morning());
        let crane = world
            .make(&mut files, "Paper crane", Kind::OTHER, None, &morning())
            .unwrap()
            .thing;
        let honey = world
            .leave(
                &mut files,
                "flat",
                Leaving::new("Honey", "food", Some("For your toast."), Some("juno")).unwrap(),
                &morning(),
            )
            .unwrap();

        world
            .leave(
                &mut files,
                "studio",
                leaving("Scarf", "clothing", None),
                &morning(),
            )
            .unwrap();

        // What she is told of says what was new to her then, and whom it is
        // for.
        let new = |here: Here, her: &Identifier| -> Vec<String> {
            here.things
                .iter()
                .filter(|thing| thing.is_new_to(her))
                .map(|thing| match thing.for_whom() {
                    Some(whom) => format!("{} for {whom}", thing.name()),
                    None => thing.name().to_owned(),
                })
                .collect()
        };
        let none: [&str; 0] = [];

        assert_eq!(
            new(world.here(&mut files, &morning()).unwrap(), &mira()),
            ["Honey for juno"]
        );
        assert_eq!(
            new(world.here(&mut files, &morning()).unwrap(), &mira()),
            none
        );
        assert_eq!(
            new(
                read_for_juno(&mut files)
                    .here(&mut files, &morning())
                    .unwrap(),
                &juno
            ),
            ["Honey for juno"]
        );

        let mut world = hers(&mut files, &morning());

        assert_eq!(
            new(world.go(&mut files, "studio", &morning()).unwrap(), &mira()),
            ["Scarf"]
        );
        assert_eq!(
            new(world.go(&mut files, "studio", &morning()).unwrap(), &mira()),
            none
        );
        assert!(!crane.is_new_to(&mira()) && !crane.is_new_to(&juno));
        assert_eq!(
            files.documents["places/flat.json"]["things"][3],
            json!({
                "id": honey.id(),
                "name": "Honey",
                "icon": "fork",
                "tint": "orange",
                "kind": "food",
                "enough": {"left": 1, "of": 1},
                "from": "person",
                "for": "juno",
                "came": "2026-11-26T09:00:00.000Z",
                "note": "For your toast.",
                "seen": ["mira", "juno"],
            })
        );
        assert_eq!(
            files.documents["places/studio.json"]["things"][1]["seen"],
            json!(["mira"])
        );
    }

    #[test]
    fn what_the_person_leaves_is_of_a_kind_with_a_note_of_1_to_280_characters() {
        let mut files = Files::default();
        let mut world = hers(&mut files, &morning());
        let (longest, longer) = ("n".repeat(280), "n".repeat(281));
        let mut left = |kind: &str, note: Option<&str>| {
            Leaving::new("A gift", kind, note, None)
                .and_then(|leaving| world.leave(&mut files, "flat", leaving, &morning()))
        };

        for (kind, note, refusal) in [
            ("vase", None, "there is no kind of thing \"vase\""),
            (
                "gift",
                Some(" \r\n "),
                "a note is not blank, and is 280 characters at most",
            ),
            (
                "gift",
                Some(longer.as_str()),
                "a note is not blank, and is 280 characters at most",
            ),
        ] {
            assert_eq!(left(kind, note).unwrap_err().to_string(), refusal);
        }

        let letter = left("letter", Some("  Dear Mira,\r\nEnjoy.\n")).unwrap();
        let other = left("other", Some(longest.as_str())).unwrap();

        assert_eq!(
            (letter.icon(), letter.tint(), letter.from(), letter.note()),
            (
                "envelope",
                "teal",
                &Hand::Person,
                Some("Dear Mira,\nEnjoy.")
            )
        );
        assert_eq!(
            (other.icon(), other.note()),
            ("grid", Some(longest.as_str()))
        );
    }

    #[test]
    fn what_the_person_leaves_is_kept_in_her_words_with_theirs_beside_each_that_is_not_theirs() {
        let mut files = Files::default();
        let mut world = hers(&mut files, &morning());
        let honey = leaving("A jar of honey", "food", Some("For your toast."));
        let mut left = |hers: [&str; 2]| {
            honey
                .clone()
                .in_her_language(hers.map(str::to_owned).to_vec())
                .and_then(|leaving| world.leave(&mut files, "flat", leaving, &morning()))
        };
        let translated = left([" ハチミツの瓶 ", "トーストに\r\nどうぞ。"]).unwrap();
        let named = left(["ハチミツ", "For your toast."]).unwrap();

        for (hers, refusal) in [
            (["ハチミツの\n瓶", "どうぞ。"], "a name is one line"),
            (
                ["ハチミツ", &"ど".repeat(281)],
                "a note is not blank, and is 280 characters at most",
            ),
        ] {
            let refused = left(hers).unwrap_err().to_string();

            assert!(refused.starts_with(refusal), "{refused}");
        }

        assert_eq!(
            (translated.name(), translated.note(), translated.written()),
            (
                "ハチミツの瓶",
                Some("トーストに\nどうぞ。"),
                &Written {
                    name: Some("A jar of honey".to_owned()),
                    note: Some("For your toast.".to_owned()),
                }
            )
        );
        assert_eq!(
            files.documents["places/flat.json"]["things"][2]["written"],
            json!({"name": "A jar of honey", "note": "For your toast."})
        );
        assert_eq!(
            files.logs[JOURNAL][0]["thing"],
            json!({"id": translated.id(), "name": "ハチミツの瓶", "written": "A jar of honey"}),
            "its line keeps what the person wrote beside her words"
        );
        assert_eq!(
            (named.note(), named.written().note.as_deref()),
            (Some("For your toast."), None)
        );
        assert_eq!(
            files.documents["places/flat.json"]["things"]
                .as_array()
                .map(Vec::len),
            Some(4),
            "what her words broke the rules of was not left"
        );
    }

    #[test]
    fn the_persons_words_for_names_and_for_what_is_done_are_made_again_in_another_language_they_choose_and_stand_on_automatic()
     {
        // The words of the world's that no words of the person's are kept
        // for, while they read `theirs`.
        fn untranslated(
            world: &mut LivingWorld,
            files: &mut Files,
            theirs: Option<&LanguageTag>,
        ) -> Vec<String> {
            let view = world.view(files, theirs, &morning()).unwrap();

            view.untranslated().into_iter().map(str::to_owned).collect()
        }

        fn keep(
            world: &mut LivingWorld,
            files: &mut Files,
            words: &[(&str, &str)],
            theirs: Option<&LanguageTag>,
        ) {
            let words = words
                .iter()
                .map(|(name, theirs)| ((*name).to_owned(), (*theirs).to_owned()))
                .collect();

            world.keep_translations(files, &words, theirs).unwrap();
        }

        let mut files = Files::default();
        let mut world = hers(&mut files, &morning());
        let (german, french) = (tag("de"), tag("fr"));
        let every = [
            "The Port",
            "The Flat",
            "Teapot",
            "Bike",
            "The Studio",
            "Proofs",
            "Reading",
        ];

        world
            .leave(
                &mut files,
                "flat",
                leaving("Honig", "food", None),
                &morning(),
            )
            .unwrap();
        world.start(&mut files, "Reading", &morning()).unwrap();
        assert_eq!(
            untranslated(&mut world, &mut files, Some(&german)),
            every,
            "the person's own words are never made"
        );

        keep(
            &mut world,
            &mut files,
            &[
                ("The Port", "Der Hafen"),
                ("The Flat", "Die Wohnung"),
                ("Teapot", "Teekanne"),
                ("Bike", "Fahrrad"),
                ("The Studio", "Das Studio"),
                ("Proofs", "Probedrucke"),
                ("Reading", "Lesen"),
            ],
            Some(&german),
        );

        let kept = world
            .view(&mut files, Some(&tag("DE")), &morning())
            .unwrap();
        let (flat, things) = &kept.places[0];

        assert_eq!(
            (
                kept.translation.as_deref(),
                flat.translation(),
                things[0].translation()
            ),
            (Some("Der Hafen"), Some("Die Wohnung"), Some("Teekanne"))
        );
        assert_eq!(files.documents[WORLD]["translatedInto"], json!("de"));
        assert_eq!(
            untranslated(&mut world, &mut files, None),
            [] as [&str; 0],
            "on Automatic, the words kept stand"
        );

        assert_eq!(untranslated(&mut world, &mut files, Some(&french)), every);

        keep(
            &mut world,
            &mut files,
            &[("The Port", "Le Port")],
            Some(&french),
        );
        assert_eq!(
            untranslated(&mut world, &mut files, Some(&french)),
            every[1..],
            "the German words not made again in French are let go"
        );

        keep(&mut world, &mut files, &[("Bike", "Vélo")], None);
        assert_eq!(
            untranslated(&mut world, &mut files, None),
            ["The Flat", "Teapot", "The Studio", "Proofs", "Reading"]
        );
        assert_eq!(
            untranslated(&mut world, &mut files, Some(&french)),
            every,
            "words made on Automatic are made again once a language is chosen"
        );
    }

    #[test]
    fn the_persons_words_for_what_is_done_are_kept_while_she_does_it_or_a_newest_line_says_she_started_it()
     {
        let mut files = Files::default();
        let mut world = hers(&mut files, &morning());
        let keep = |world: &mut LivingWorld, files: &mut Files, what: &str, theirs: &str| {
            let words = BTreeMap::from([(what.to_owned(), theirs.to_owned())]);

            world.keep_translations(files, &words, None).unwrap();
        };

        world.start(&mut files, "Reading", &morning()).unwrap();
        keep(&mut world, &mut files, "Reading", "Lecture");
        world.start(&mut files, "Sketching", &morning()).unwrap();
        keep(&mut world, &mut files, "Sketching", "Croquis");
        assert_eq!(
            files.documents[WORLD]["doingTranslations"],
            json!({"Reading": "Lecture", "Sketching": "Croquis"}),
            "a line of the newest still says she started reading"
        );

        files
            .logs
            .get_mut(JOURNAL)
            .unwrap()
            .retain(|line| line["doing"] != "Reading");
        keep(&mut world, &mut files, "Sketching", "Croquis");
        assert_eq!(
            files.documents[WORLD]["doingTranslations"],
            json!({"Sketching": "Croquis"})
        );
    }

    #[test]
    fn a_journal_line_keeps_the_persons_words_its_names_had_while_they_read_that_language() {
        // The place each line of the journal names, newest first, with the
        // person's words for it, while they read `theirs`.
        fn places(
            world: &mut LivingWorld,
            files: &mut Files,
            theirs: Option<&LanguageTag>,
        ) -> Vec<(String, Option<String>)> {
            let view = world.view(files, theirs, &morning()).unwrap();

            view.journal
                .into_iter()
                .map(|line| (line.place.name, line.place.translation))
                .collect()
        }

        let mut files = Files::default();
        let mut world = hers(&mut files, &morning());
        let german = tag("de");
        let words = BTreeMap::from(
            [("The Flat", "Die Wohnung"), ("Teapot", "Teekanne")]
                .map(|(name, theirs)| (name.to_owned(), theirs.to_owned())),
        );

        world
            .keep_translations(&mut files, &words, Some(&german))
            .unwrap();

        let teapot = world
            .use_thing(&mut files, "Teapot", &morning())
            .unwrap()
            .thing;

        world.go(&mut files, "studio", &morning()).unwrap();
        assert_eq!(
            files.logs[JOURNAL],
            [
                json!({
                    "when": "2026-11-26T09:00:00.000Z",
                    "who": {"character": "mira"},
                    "what": "used",
                    "place": {"id": "flat", "name": "The Flat", "translation": "Die Wohnung"},
                    "thing": {"id": teapot.id(), "name": "Teapot", "translation": "Teekanne"},
                    "translatedInto": "de",
                }),
                json!({
                    "when": "2026-11-26T09:00:00.000Z",
                    "who": {"character": "mira"},
                    "what": "went",
                    "place": {"id": "studio", "name": "The Studio"},
                }),
            ]
        );

        let flat = ("The Flat".to_owned(), Some("Die Wohnung".to_owned()));
        let studio = ("The Studio".to_owned(), None);

        assert_eq!(
            places(&mut world, &mut files, Some(&german)),
            [studio.clone(), flat.clone()]
        );
        assert_eq!(places(&mut world, &mut files, None), [studio.clone(), flat]);
        assert_eq!(
            places(&mut world, &mut files, Some(&tag("fr"))),
            [studio, ("The Flat".to_owned(), None)]
        );
    }

    #[test]
    fn the_view_holds_its_places_in_order_each_character_living_there_and_the_newest_journal_lines_first()
     {
        let mut files = Files::default();
        let mut world = hers(&mut files, &morning());
        let noon = at("2026-11-26T12:00:00.000Z");
        // Each place by its id, with what is in it.
        let places = |view: &View| -> Vec<String> {
            view.places
                .iter()
                .map(|(place, things)| {
                    let things: Vec<&str> = things.iter().map(Thing::name).collect();

                    format!("{}: {}", place.id(), things.join("; "))
                })
                .collect()
        };
        let fresh = world.view(&mut files, None, &morning()).unwrap();
        let teapot = fresh.places[0].1[0].id().to_owned();

        assert_eq!(fresh.name, "The Port");
        assert_eq!(places(&fresh), ["flat: Teapot; Bike", "studio: Proofs"]);
        assert_eq!(fresh.journal, []);

        world
            .make(&mut files, "Toast", Kind::OTHER, None, &noon)
            .unwrap();
        world
            .leave(&mut files, "studio", leaving("Honey", "food", None), &noon)
            .unwrap();
        world.remove(&mut files, &teapot, &noon).unwrap();
        world
            .start(&mut files, "Reading the proofs", &noon)
            .unwrap();

        let view = world.view(&mut files, None, &noon).unwrap();
        let her = &view.characters[&mira()];
        let reading = Doing {
            what: "Reading the proofs".to_owned(),
            since: noon.clone(),
        };

        assert_eq!(
            places(&view),
            ["flat: Bike; Toast", "studio: Proofs; Honey"]
        );
        assert_eq!(
            (her.place.as_str(), &her.since, &her.doing, &her.sleep),
            ("flat", &morning(), &Some(reading), &None)
        );
        assert_eq!(
            view.journal
                .iter()
                .map(|entry| (
                    entry.who.clone(),
                    entry.what,
                    entry.thing.as_ref().map(|thing| thing.name.as_str()),
                    entry.doing.as_deref()
                ))
                .collect::<Vec<_>>(),
            [
                (
                    Hand::Character(mira()),
                    Deed::Started,
                    None,
                    Some("Reading the proofs")
                ),
                (Hand::Person, Deed::Removed, Some("Teapot"), None),
                (Hand::Person, Deed::Left, Some("Honey"), None),
                (Hand::Character(mira()), Deed::Made, Some("Toast"), None),
            ]
        );

        let one = at("2026-11-26T13:00:00.000Z");

        world.go_to_sleep(&mut files, &one).unwrap();
        assert_eq!(
            world.view(&mut files, None, &one).unwrap().characters[&mira()].sleep,
            Some(Sleep {
                asleep: true,
                since: one.clone(),
            })
        );

        let journal = files.logs.get_mut(JOURNAL).unwrap();

        for place in 0..199 {
            journal.push(json!({
                "when": noon,
                "who": {"character": "mira"},
                "what": "went",
                "place": {"id": format!("place-{place}"), "name": format!("Place {place}")},
            }));
        }

        journal.push(Value::Null);

        let mut world = hers(&mut files, &one);
        let journal = world.view(&mut files, None, &one).unwrap().journal;

        assert_eq!(
            (
                journal.len(),
                journal[0].place.name.as_str(),
                journal[198].place.name.as_str()
            ),
            (199, "Place 198", "Place 0")
        );
        assert_eq!(
            world.passed_over(),
            [
                "a line of the journal does not read, and was passed over: invalid type: null, \
              expected struct Entry"
            ]
        );
    }

    #[test]
    fn a_world_kept_before_bodies_and_kinds_reads_as_it_is() {
        let mut files = Files::default();
        let came = "2026-11-26T09:00:00.000Z";

        files.documents.insert(
            WORLD.to_owned(),
            json!({
                "name": "The Port",
                "places": [
                    {"id": "flat", "name": "The Flat", "icon": "bed", "tint": "indigo"},
                    {"id": "studio", "name": "The Studio", "icon": "grid", "tint": "gray"},
                ],
                "characters": {"mira": {"place": "studio", "since": came}},
            }),
        );
        files.documents.insert(
            "places/studio.json".to_owned(),
            json!({"things": [
                {"id": "a", "name": "Proofs", "icon": "grid", "tint": "gray", "from": "world", "came": came},
                {"id": "b", "name": "Honey", "icon": "fork", "tint": "orange", "from": "person", "came": came, "seen": ["mira"]},
            ]}),
        );
        files.logs.insert(
            JOURNAL.to_owned(),
            vec![json!({
                "when": came,
                "who": {"character": "mira"},
                "what": "went",
                "place": {"id": "studio", "name": "The Studio"},
            })],
        );

        let kept = (files.documents.clone(), files.logs.clone());
        let now = at("2026-12-07T09:00:00.000Z");
        let mut world =
            LivingWorld::read(&mut files, Some(&port()), &mira(), None, &[mira()], &now).unwrap();
        let view = world.view(&mut files, None, &now).unwrap();
        let her = &view.characters[&mira()];

        assert_eq!((files.documents.clone(), files.logs.clone()), kept);
        assert_eq!(world.passed_over(), [] as [String; 0]);
        assert_eq!(
            (her.place.as_str(), &her.since, &her.doing, &her.sleep),
            ("studio", &morning(), &None, &None)
        );
        assert!(!world.is_asleep());
        assert_eq!(
            view.places[1]
                .1
                .iter()
                .map(|thing| (thing.name(), thing.kind(), thing.enough()))
                .collect::<Vec<_>>(),
            [("Proofs", Kind::OTHER, None), ("Honey", Kind::OTHER, None)]
        );
        assert_eq!(view.journal.len(), 1);
    }

    #[test]
    fn every_look_brings_everyone_living_there_up_to_now_first_in_the_order_things_happened() {
        let mut files = Files::default();
        let ordinary = needs(&json!({}));
        let read = |files: &mut Files, her: &Identifier, now: &str| {
            LivingWorld::read(
                files,
                Some(&port()),
                her,
                Some(&ordinary),
                &both(),
                &at(now),
            )
            .unwrap()
        };

        read(&mut files, &juno(), "2026-12-07T00:00:00.000Z");
        read(&mut files, &mira(), "2026-12-07T06:00:00.000Z");

        let kept = (files.documents.clone(), files.logs.clone());
        let mut quiet = read(&mut files, &mira(), "2026-12-07T18:00:00.000Z");

        quiet
            .here(&mut files, &at("2026-12-07T18:52:04.528Z"))
            .unwrap();
        assert_eq!(
            (files.documents.clone(), files.logs.clone()),
            kept,
            "a look in which nothing happened by itself writes nothing"
        );
        assert!(!quiet.happened_by_itself());

        let world = read(&mut files, &mira(), "2026-12-09T00:00:00.000Z");

        assert!(world.happened_by_itself());
        // A line that happened by itself, at the flat where she is.
        let line = |when: &str, who: &str, what: &str| {
            json!({
                "when": when,
                "who": {"character": who},
                "what": what,
                "place": {"id": "flat", "name": "The Flat"},
            })
        };

        assert_eq!(
            files.logs[JOURNAL],
            [
                line("2026-12-07T18:52:04.529Z", "juno", "fell_asleep"),
                line("2026-12-08T00:52:04.529Z", "mira", "fell_asleep"),
                line("2026-12-08T04:18:06.794Z", "juno", "woke_up"),
                line("2026-12-08T10:18:06.794Z", "mira", "woke_up"),
                line("2026-12-08T23:10:11.323Z", "juno", "fell_asleep"),
            ]
        );
        assert_eq!(
            [
                &files.documents[WORLD]["characters"]["mira"]["sleep"],
                &files.documents[WORLD]["characters"]["juno"]["sleep"],
            ],
            [
                &json!({"asleep": false, "since": "2026-12-08T10:18:06.794Z"}),
                &json!({"asleep": true, "since": "2026-12-08T23:10:11.323Z"}),
            ]
        );
        assert!(!world.is_asleep());
    }

    #[test]
    fn one_who_lives_there_no_longer_is_left_as_she_was_and_comes_back_with_none_of_the_time_between()
     {
        let mut files = Files::default();
        let ordinary = needs(&json!({}));
        let read = |files: &mut Files, her: &Identifier, residents: &[Identifier], now: &str| {
            LivingWorld::read(
                files,
                Some(&port()),
                her,
                Some(&ordinary),
                residents,
                &at(now),
            )
            .unwrap()
        };
        let (six, eight, two_days_on) = (
            "2026-12-07T06:00:00.000Z",
            "2026-12-07T08:00:00.000Z",
            "2026-12-09T08:00:00.000Z",
        );
        let mut new = read(&mut files, &juno(), &both(), six);

        assert_eq!(new.her().place.as_str(), "flat");
        new.go(&mut files, "studio", &at(six)).unwrap();
        new.make(&mut files, "Kite", Kind::OTHER, None, &at(six))
            .unwrap();

        let mut before = read(&mut files, &juno(), &both(), eight);
        let as_she_left = strengths(&mut before, &mut files, &at(eight));
        let mut world = read(&mut files, &mira(), &[mira()], eight);
        let left = files.documents[WORLD]["characters"]["juno"].clone();
        let view = world.view(&mut files, None, &at(eight)).unwrap();

        assert_eq!(left["away"], json!(eight));
        assert_eq!(view.characters.keys().collect::<Vec<_>>(), [&mira()]);
        assert_eq!(
            view.places[1].1.iter().map(Thing::name).collect::<Vec<_>>(),
            ["Proofs", "Kite"]
        );
        assert_eq!(
            world.go(&mut files, "studio", &at(eight)).unwrap().with_her,
            []
        );
        assert_eq!(
            world
                .leave(
                    &mut files,
                    "flat",
                    Leaving::new("Scarf", "clothing", None, Some("juno")).unwrap(),
                    &at(eight),
                )
                .unwrap_err()
                .to_string(),
            "there is no character \"juno\" living in The Port"
        );

        read(&mut files, &mira(), &[mira()], two_days_on);
        assert_eq!(files.documents[WORLD]["characters"]["juno"], left);

        let kept = (files.documents.clone(), files.logs.clone());
        // Read for her while she lives there no longer, as a turn of hers
        // still running when she is switched off reads it.
        let refused = LivingWorld::read(
            &mut files,
            Some(&port()),
            &juno(),
            Some(&ordinary),
            &[mira()],
            &at(two_days_on),
        )
        .unwrap_err();

        assert_eq!(
            p02_shared::error_chain(&refused),
            "the plugin store failed: she does not live in this world now"
        );
        assert_eq!((files.documents.clone(), files.logs.clone()), kept);

        let mut back = read(&mut files, &juno(), &both(), two_days_on);

        assert_eq!(
            (back.her().place.as_str(), &back.her().since),
            ("studio", &at("2026-12-09T06:00:00.000Z"))
        );
        assert_eq!(
            strengths(&mut back, &mut files, &at(two_days_on)),
            as_she_left
        );
        assert_eq!(
            files.logs[JOURNAL]
                .iter()
                .filter(|line| line["who"]["character"] == "juno")
                .map(|line| line["what"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["went", "made"]
        );
        assert_eq!(
            back.here(&mut files, &at(two_days_on)).unwrap().with_her,
            [mira()]
        );
    }

    #[test]
    fn she_goes_to_sleep_and_whatever_she_does_in_her_world_next_wakes_her_first() {
        let mut files = Files::default();
        let mut world = hers(&mut files, &morning());

        world.start(&mut files, "Reading", &morning()).unwrap();
        world
            .go_to_sleep(&mut files, &at("2026-11-26T10:00:00.000Z"))
            .unwrap();

        let asleep = (files.documents.clone(), files.logs.clone());
        let eleven = at("2026-11-26T11:00:00.000Z");

        world.go_to_sleep(&mut files, &eleven).unwrap();
        world.here(&mut files, &eleven).unwrap();
        assert!(matches!(
            world.use_thing(&mut files, "Spoon", &eleven),
            Err(WorldError::NotHere { .. })
        ));
        assert!(world.is_asleep());
        assert_eq!(
            (files.documents.clone(), files.logs.clone()),
            asleep,
            "going to sleep again, being told where she is, or a deed refused, wakes her not"
        );
        assert_eq!(
            files.documents[WORLD]["characters"]["mira"],
            json!({
                "place": "flat",
                "since": "2026-11-26T09:00:00.000Z",
                "sleep": {"asleep": true, "since": "2026-11-26T10:00:00.000Z"},
            }),
            "what she was doing is over"
        );

        let mut slept = "2026-11-26T10:00:00.000Z".to_owned();

        for (hour, deed) in (12..).zip(["went", "made", "used", "started"]) {
            let wakes = format!("2026-11-26T{hour}:30:00.000Z");

            match deed {
                "went" => drop(world.go(&mut files, "studio", &at(&wakes)).unwrap()),
                "made" => drop(
                    world
                        .make(&mut files, "Tea", Kind::OTHER, None, &at(&wakes))
                        .unwrap(),
                ),
                "used" => drop(world.use_thing(&mut files, "Tea", &at(&wakes)).unwrap()),
                _ => world.start(&mut files, "Drawing", &at(&wakes)).unwrap(),
            }

            let newest: Vec<(&str, &str)> = files.logs[JOURNAL]
                .iter()
                .rev()
                .take(3)
                .rev()
                .map(|line| {
                    (
                        line["what"].as_str().unwrap(),
                        line["when"].as_str().unwrap(),
                    )
                })
                .collect();

            assert!(!world.is_asleep(), "{deed}");
            assert_eq!(
                newest,
                [
                    ("went_to_sleep", slept.as_str()),
                    ("woke_up", wakes.as_str()),
                    (deed, wakes.as_str()),
                ]
            );

            slept = format!("2026-11-26T{}:00:00.000Z", hour + 1);
            world.go_to_sleep(&mut files, &at(&slept)).unwrap();
        }
    }

    #[test]
    fn what_is_kept_from_her_words_says_so_on_her_deeds_and_the_waking_they_cause_alone() {
        let mut files = Files::default();
        let ordinary = needs(&json!({}));
        let read = |files: &mut Files, now: &Timestamp| {
            LivingWorld::read(
                files,
                Some(&port()),
                &mira(),
                Some(&ordinary),
                &[mira()],
                now,
            )
            .unwrap()
        };
        let (six, asleep_by_herself) = (
            at("2026-12-07T06:00:00.000Z"),
            at("2026-12-08T03:00:00.000Z"),
        );
        let mut world = read(&mut files, &six);

        world
            .leave(&mut files, "studio", leaving("Honey", "food", None), &six)
            .unwrap();
        world.kept_from_her_words();
        world.go(&mut files, "studio", &asleep_by_herself).unwrap();
        world
            .make(
                &mut files,
                "Tea",
                Kind::named("drink").unwrap(),
                Some(2),
                &asleep_by_herself,
            )
            .unwrap();

        assert_eq!(
            files.logs[JOURNAL]
                .iter()
                .map(|line| (line["what"].as_str().unwrap(), line.get("kept")))
                .collect::<Vec<_>>(),
            [
                ("left", None),
                ("fell_asleep", None),
                ("woke_up", Some(&json!(true))),
                ("went", Some(&json!(true))),
                ("made", Some(&json!(true))),
            ]
        );

        let view = read(&mut files, &asleep_by_herself)
            .view(&mut files, None, &asleep_by_herself)
            .unwrap();

        assert_eq!(
            view.journal
                .iter()
                .map(|line| (line.what, line.kept))
                .collect::<Vec<_>>(),
            [
                (Deed::Made, true),
                (Deed::Went, true),
                (Deed::WokeUp, true),
                (Deed::FellAsleep, false),
                (Deed::Left, false),
            ],
            "a line without it reads as not kept"
        );
        assert!(
            view.places[1]
                .1
                .iter()
                .any(|thing| thing.is_new_to(&mira())),
            "she was not told of what is where she went"
        );
    }

    #[test]
    fn what_is_kept_from_her_words_makes_nothing_that_is_already_where_she_is() {
        let mut files = Files::default();
        let mut world = hers(&mut files, &morning());
        let drink = Kind::named("drink").unwrap();
        let tea = world
            .make(&mut files, "Tea", drink, Some(3), &morning())
            .unwrap();

        world.kept_from_her_words();

        assert_eq!(
            world
                .make(&mut files, " tea ", drink, None, &morning())
                .unwrap(),
            tea,
            "her words mean the tea that is there"
        );
        assert_eq!(
            files.documents["places/flat.json"]["things"]
                .as_array()
                .unwrap()
                .len(),
            3
        );
        assert_eq!(files.logs[JOURNAL].len(), 1);
    }

    #[test]
    fn each_thing_that_eases_a_need_eases_it() {
        let mut files = Files::default();
        let package = needs(&json!({"own": [sweet_tooth(10)]}));
        let mut world = LivingWorld::read(
            &mut files,
            Some(&port()),
            &mira(),
            Some(&package),
            &both(),
            &at("2026-12-07T08:00:00.000Z"),
        )
        .unwrap();
        let mut left = |files: &mut Files, place: &str, leaving: Leaving| {
            world
                .leave(files, place, leaving, &at("2026-12-07T08:00:00.000Z"))
                .unwrap();
        };

        left(&mut files, "flat", leaving("Bread", "food", None));
        left(
            &mut files,
            "flat",
            leaving("Milk", "drink", None).enough_for(2).unwrap(),
        );
        left(
            &mut files,
            "studio",
            leaving("Chocolate Cake", "food", None),
        );

        let noon = at("2026-12-07T12:00:00.000Z");
        // Her hunger, tiredness and sweet tooth at `now`.
        let felt = |world: &mut LivingWorld, files: &mut Files, now: &str| {
            strengths(world, files, &at(now))
        };

        assert_eq!(
            felt(&mut world, &mut files, "2026-12-07T12:00:00.000Z"),
            [52_000, 21_200, 40_000]
        );
        world.use_thing(&mut files, "Milk", &noon).unwrap();
        assert_eq!(
            felt(&mut world, &mut files, "2026-12-07T12:00:00.000Z"),
            [27_000, 21_200, 40_000],
            "a drink"
        );
        world.use_thing(&mut files, "Bread", &noon).unwrap();
        assert_eq!(
            felt(&mut world, &mut files, "2026-12-07T12:00:00.000Z"),
            [0, 21_200, 40_000],
            "food"
        );

        let three = at("2026-12-07T15:00:00.000Z");

        world.go(&mut files, "studio", &three).unwrap();
        assert_eq!(
            felt(&mut world, &mut files, "2026-12-07T15:00:00.000Z"),
            [39_000, 37_100, 70_000]
        );
        world
            .use_thing(&mut files, "chocolate CAKE", &three)
            .unwrap();
        assert_eq!(
            felt(&mut world, &mut files, "2026-12-07T15:00:00.000Z"),
            [0, 37_100, 0],
            "using a thing whose name holds a word her own need is eased by"
        );
        world
            .start(&mut files, "Baking a Cake", &at("2026-12-07T16:00:00.000Z"))
            .unwrap();
        assert_eq!(
            felt(&mut world, &mut files, "2026-12-07T16:00:00.000Z"),
            [13_000, 42_400, 0],
            "starting something whose name holds it"
        );
    }

    #[test]
    fn her_needs_follow_her_package_whenever_it_is_at_hand_and_stand_as_kept_when_it_is_not() {
        let mut files = Files::default();
        let plain = needs(&json!({"ratios": {"hunger": 1.5}}));
        let sweet = |hours: u32| {
            needs(&json!({
                "ratios": {"hunger": 1.5, "sweet-tooth": 2},
                "own": [sweet_tooth(hours)],
            }))
        };
        let read = |files: &mut Files, her: &Identifier, package: Option<&NeedsDefinition>, now| {
            LivingWorld::read(files, Some(&port()), her, package, &both(), &at(now)).unwrap()
        };
        // Her needs as her world keeps them.
        let kept =
            |files: &Files, her: &str| files.documents[WORLD]["characters"][her]["needs"].clone();
        let level = |strength: u32, ratio: u32| json!({"strength": strength, "ratio": ratio});
        let (eight, ten, eleven, noon) = (
            "2026-12-07T08:00:00.000Z",
            "2026-12-07T10:00:00.000Z",
            "2026-12-07T11:00:00.000Z",
            "2026-12-07T12:00:00.000Z",
        );

        read(&mut files, &mira(), Some(&plain), eight);
        assert_eq!(
            kept(&files, "mira"),
            json!({
                "on": true,
                "asOf": eight,
                "levels": {
                    "hunger": level(0, 150),
                    "tiredness": level(0, 100),
                },
            }),
            "made"
        );

        let made = files.documents.clone();
        let mut world = read(&mut files, &mira(), Some(&plain), ten);

        assert_eq!(files.documents, made, "kept as they are");
        world
            .set_speed(&mut files, "hunger", "very_quickly", &at(ten))
            .unwrap();
        read(&mut files, &mira(), Some(&sweet(12)), eleven);
        assert_eq!(
            kept(&files, "mira"),
            json!({
                "on": true,
                "asOf": eleven,
                "levels": {
                    "hunger": level(65_000, 200),
                    "tiredness": level(15_900, 100),
                    "sweet-tooth": {"strength": 0, "ratio": 200, "hours": 12},
                },
            }),
            "a need she has and no level for begins at nothing, and a ratio kept stays"
        );

        read(&mut files, &juno(), Some(&plain), eleven);

        let hers_kept = kept(&files, "juno");

        read(&mut files, &mira(), Some(&sweet(6)), noon);
        assert_eq!(
            kept(&files, "mira")["levels"]["sweet-tooth"],
            json!({"strength": 16_666, "ratio": 200, "hours": 6}),
            "a need of her own takes her package's hours"
        );
        assert_eq!(
            kept(&files, "juno"),
            hers_kept,
            "another character's, whose package is not at hand, stand as kept"
        );

        // A level kept for a need of the list's that the list no longer has.
        files.documents.get_mut(WORLD).unwrap()["characters"]["mira"]["needs"]["levels"]["thirst"] =
            level(5_000, 100);

        assert_eq!(
            read(&mut files, &mira(), Some(&plain), noon).passed_over(),
            [] as [String; 0]
        );
        assert_eq!(
            kept(&files, "mira")["levels"]
                .as_object()
                .map(|levels| levels.keys().cloned().collect::<Vec<_>>()),
            Some(["hunger", "tiredness"].map(str::to_owned).to_vec()),
            "a need she no longer has is let go without a word, of her own or of the list's"
        );

        read(&mut files, &mira(), None, noon);
        assert_eq!(
            kept(&files, "mira"),
            Value::Null,
            "her package says she has none"
        );
    }

    #[test]
    fn the_person_switches_her_needs_off_and_on_and_sets_how_quickly_one_grows() {
        let mut files = Files::default();
        let ordinary = needs(&json!({}));
        let mut world = LivingWorld::read(
            &mut files,
            Some(&port()),
            &mira(),
            Some(&ordinary),
            &both(),
            &at("2026-12-07T08:00:00.000Z"),
        )
        .unwrap();

        world
            .switch_needs(&mut files, false, &at("2026-12-07T10:00:00.000Z"))
            .unwrap();

        let three = at("2026-12-07T15:00:00.000Z");
        let off = [26_000, 10_600];

        assert!(!world.needs(&mut files, &three).unwrap().unwrap().on);
        assert_eq!(
            strengths(&mut world, &mut files, &three),
            off,
            "they stand still"
        );
        world.use_thing(&mut files, "Teapot", &three).unwrap();
        assert_eq!(
            strengths(&mut world, &mut files, &three),
            off,
            "nothing eases them"
        );

        world.switch_needs(&mut files, true, &three).unwrap();
        assert_eq!(
            strengths(&mut world, &mut files, &at("2026-12-07T16:00:00.000Z")),
            [39_000, 15_900],
            "they go on from where they stood"
        );

        world
            .set_speed(
                &mut files,
                "hunger",
                "very_quickly",
                &at("2026-12-07T16:00:00.000Z"),
            )
            .unwrap();
        assert_eq!(
            strengths(&mut world, &mut files, &at("2026-12-07T17:00:00.000Z"))[0],
            65_000
        );

        let five = at("2026-12-07T17:00:00.000Z");

        for (need, speed, refusal) in [
            ("thirst", "slowly", "she has no need \"thirst\""),
            ("hunger", "at once", "there is no speed \"at once\""),
        ] {
            assert_eq!(
                world
                    .set_speed(&mut files, need, speed, &five)
                    .unwrap_err()
                    .to_string(),
                refusal
            );
        }

        let mut without =
            LivingWorld::read(&mut files, Some(&port()), &juno(), None, &both(), &five).unwrap();

        assert_eq!(without.needs(&mut files, &five).unwrap(), None);
        assert_eq!(
            without
                .switch_needs(&mut files, false, &five)
                .unwrap_err()
                .to_string(),
            "she has no needs"
        );
    }

    /// What each plugin of the world tells her where she is, by what its
    /// `tells` answers, in their order: up to three lines, each one line
    /// that is not blank, of 200 characters at most, or nothing. Any other
    /// answer, or a call that fails, tells nothing and is said among what
    /// was passed over; a world read with no package at hand has no plugin.
    #[test]
    fn its_plugins_tell_her_what_they_answer_and_a_failed_call_is_said_among_what_was_passed_over()
    {
        let telling = |answers: &str| {
            plugin(
                "rain",
                false,
                &format!("export function tells({{ her }}) {{ {answers} }}"),
            )
        };
        let told = |package: &WorldDefinition| {
            let mut files = Files::default();
            let mut world = LivingWorld::read(
                &mut files,
                Some(package),
                &mira(),
                None,
                &both(),
                &morning(),
            )
            .unwrap();
            let told: Vec<(String, Vec<String>)> = world
                .tells(&files, &morning())
                .unwrap()
                .into_iter()
                .map(|(plugin, lines)| (plugin.to_string(), lines))
                .collect();

            (told, world.passed_over().to_vec())
        };
        let untold = "The rain's tells failed: its answer is not up to three lines, each one line \
                      that is not blank, of 200 characters at most";

        for (answers, lines) in [
            ("return ['It rains.'];", Ok(vec!["It rains."])),
            (
                "return [`${her.id} is in ${her.place}.`, 'The barge is late.', 'Gulls.'];",
                Ok(vec!["mira is in flat.", "The barge is late.", "Gulls."]),
            ),
            ("", Ok(Vec::new())),
            ("return null;", Ok(Vec::new())),
            ("return [];", Ok(Vec::new())),
            ("return ['One.', 'Two.', 'Three.', 'Four.'];", Err(untold)),
            (&format!("return ['{}'];", "a".repeat(201)), Err(untold)),
            ("return ['Two\\nlines.'];", Err(untold)),
            ("return [' '];", Err(untold)),
            ("return 'It rains.';", Err(untold)),
            ("return [7];", Err(untold)),
            (
                "throw new Error('storm');",
                Err("The rain's tells failed: it threw Error: storm"),
            ),
        ] {
            let expected = match lines {
                Ok(lines) if lines.is_empty() => (Vec::new(), Vec::new()),
                Ok(lines) => (
                    vec![(
                        "rain".to_owned(),
                        lines.into_iter().map(str::to_owned).collect(),
                    )],
                    Vec::new(),
                ),
                Err(failure) => (Vec::new(), vec![failure.to_owned()]),
            };

            assert_eq!(
                told(&port().with_plugins(vec![telling(answers)])),
                expected,
                "{answers}"
            );
        }

        let quiet = plugin("fishing", false, "export function used() {}");
        let barge = plugin(
            "barge",
            false,
            "export function tells() { return ['The barge is in.']; }",
        );
        let both_told = port().with_plugins(vec![telling("return ['It rains.'];"), quiet, barge]);

        assert_eq!(
            told(&both_told).0,
            [
                ("rain".to_owned(), vec!["It rains.".to_owned()]),
                ("barge".to_owned(), vec!["The barge is in.".to_owned()]),
            ]
        );

        let mut files = Files::default();

        hers(&mut files, &morning());

        let mut without =
            LivingWorld::read(&mut files, None, &mira(), None, &both(), &morning()).unwrap();

        assert_eq!(without.tells(&files, &morning()).unwrap(), Vec::new());
    }

    /// A world's plugins are its package's, then those the person added, in
    /// the order they added them, each made from the file the world keeps
    /// of it; one whose file no longer makes a plugin is passed over and
    /// said, and the world reads on.
    #[test]
    fn its_plugins_are_its_packages_then_those_added_and_one_no_longer_a_plugin_is_passed_over() {
        let file = |id: &str| {
            format!(
                "export const manifest = {{format: 'project02.world-plugin.v1', id: '{id}', name: \
                 'The {id}', summary: 'A plugin.', version: '1.0.0', icon: 'cloud', tint: 'blue'}};"
            )
        };
        let package = port().with_plugins(vec![plugin("rain", false, "")]);
        let mut files = Files::default();

        files.documents.insert(
            "plugins.json".to_owned(),
            json!({"added": ["tide", "gulls", "bell"]}),
        );
        files
            .texts
            .insert("plugins/tide.txt".to_owned(), file("tide"));
        files.texts.insert(
            "plugins/gulls.txt".to_owned(),
            "export function tells() {}".to_owned(),
        );
        files
            .texts
            .insert("plugins/bell.txt".to_owned(), file("bell"));

        let mut world = LivingWorld::read(
            &mut files,
            Some(&package),
            &mira(),
            None,
            &both(),
            &morning(),
        )
        .unwrap();
        let plugins: Vec<(String, bool)> = world
            .view(&mut files, None, &morning())
            .unwrap()
            .plugins
            .into_iter()
            .map(|seen| (seen.plugin.id().to_string(), seen.added))
            .collect();

        assert_eq!(
            plugins,
            [
                ("rain".to_owned(), false),
                ("tide".to_owned(), true),
                ("bell".to_owned(), true),
            ]
        );
        assert_eq!(
            world.passed_over(),
            [
                "the plugin \"gulls\" added from a file was passed over: the plugin exports no \
                 manifest"
            ]
        );
    }

    /// A plugin begins once in a world, the first time it is read with the
    /// plugin at hand, at that read's instant; a `began` that fails keeps
    /// nothing, is said among what was passed over, and is called again at
    /// the next read.
    #[test]
    fn a_plugin_begins_once_and_a_began_that_failed_begins_at_the_next_read() {
        let barge = plugin(
            "barge",
            true,
            "export function began() {
                if (world.time.now() < Date.parse('2026-11-26T10:00:00.000Z')) {
                    throw new Error('the quay is closed');
                }

                world.things.put({place: 'flat', name: 'Crate'});
            }",
        );
        let package = port().with_plugins(vec![barge]);
        let mut files = Files::default();
        let read = |files: &mut Files, now: &str| {
            let world =
                LivingWorld::read(files, Some(&package), &mira(), None, &both(), &at(now)).unwrap();
            let flat: Vec<String> = files.documents["places/flat.json"]["things"]
                .as_array()
                .unwrap()
                .iter()
                .map(|thing| thing["name"].as_str().unwrap().to_owned())
                .collect();

            (
                flat,
                world.passed_over().to_vec(),
                world.happened_by_itself(),
            )
        };

        assert_eq!(
            read(&mut files, "2026-11-26T09:00:00.000Z"),
            (
                vec!["Teapot".to_owned(), "Bike".to_owned()],
                vec!["The barge's began failed: it threw Error: the quay is closed".to_owned()],
                false
            )
        );
        assert!(!files.documents.contains_key("plugins/barge.json"));
        assert_eq!(
            read(&mut files, "2026-11-26T10:30:00.000Z"),
            (
                vec!["Teapot".to_owned(), "Bike".to_owned(), "Crate".to_owned()],
                Vec::new(),
                true
            )
        );
        assert_eq!(
            read(&mut files, "2026-11-26T11:00:00.000Z"),
            (
                vec!["Teapot".to_owned(), "Bike".to_owned(), "Crate".to_owned()],
                Vec::new(),
                false
            )
        );
        assert_eq!(
            deeds(&files, 0),
            [(
                "2026-11-26T10:30:00.000Z".to_owned(),
                json!({"plugin": "barge"}),
                "left".to_owned(),
                Some("Crate".to_owned())
            )]
        );
    }

    /// What came due by a read rings then, soonest first among all the
    /// world's plugins, each at its own time, which the call reads and the
    /// journal says, in order with what happened by itself to those living
    /// there; each is let go, whether its call succeeds or fails.
    #[test]
    fn due_rings_run_soonest_first_at_their_own_times_and_are_let_go_whether_or_not_they_fail() {
        let barge = plugin(
            "barge",
            true,
            "export function began() {
                world.rings.set({id: 'noon', at: Date.parse('2026-12-07T12:00:00.000Z')});
                world.rings.set({id: 'evening', at: Date.parse('2026-12-07T20:00:00.000Z')});
            }

            export function rang(ring) {
                const time = new Date(world.time.now()).toISOString().slice(11, 16);

                world.things.put({place: 'flat', name: `${ring.id} at ${time}`});
            }",
        );
        let weather = plugin(
            "weather",
            false,
            "export function began() {
                world.rings.set({id: 'storm', at: Date.parse('2026-12-07T19:00:00.000Z')});
            }

            export function rang() {
                throw new Error('a storm');
            }",
        );
        let package = port().with_plugins(vec![barge, weather]);
        let ordinary = needs(&json!({}));
        let mut files = Files::default();
        let read = |files: &mut Files, now: &str| {
            LivingWorld::read(
                files,
                Some(&package),
                &juno(),
                Some(&ordinary),
                &both(),
                &at(now),
            )
            .unwrap()
        };

        read(&mut files, "2026-12-07T00:00:00.000Z");

        let begun = files.logs.get(JOURNAL).map_or(0, Vec::len);
        let world = read(&mut files, "2026-12-07T21:00:00.000Z");
        let ringing =
            |plugin: &str| files.documents[&format!("plugins/{plugin}.json")]["rings"].clone();

        assert_eq!(
            deeds(&files, begun),
            [
                (
                    "2026-12-07T12:00:00.000Z".to_owned(),
                    json!({"plugin": "barge"}),
                    "left".to_owned(),
                    Some("noon at 12:00".to_owned())
                ),
                (
                    "2026-12-07T18:52:04.529Z".to_owned(),
                    json!({"character": "juno"}),
                    "fell_asleep".to_owned(),
                    None
                ),
                (
                    "2026-12-07T20:00:00.000Z".to_owned(),
                    json!({"plugin": "barge"}),
                    "left".to_owned(),
                    Some("evening at 20:00".to_owned())
                ),
            ]
        );
        assert_eq!(
            world.passed_over(),
            ["The weather's rang failed: it threw Error: a storm"]
        );
        assert!(world.happened_by_itself());
        assert_eq!(
            [ringing("barge"), ringing("weather")],
            [json!([]), json!([])]
        );
    }

    /// A call that fails, by throwing or by keeping more than the world
    /// holds, keeps nothing of what it stored, set or put, and is said
    /// among what was passed over.
    #[test]
    fn a_failing_call_keeps_nothing_of_what_it_stored_set_or_put() {
        let doing = "world.storage.set('crates', 1);
            world.rings.set({id: 'tide', at: Date.parse('2027-01-01T00:00:00.000Z')});
            world.things.put({place: 'flat', name: 'Crate'});";
        let sunk = plugin(
            "barge",
            true,
            &format!("export function began() {{ {doing} throw new Error('it sank'); }}"),
        );
        let hoard = plugin(
            "hoard",
            true,
            &format!(
                "export function began() {{ {doing} world.storage.set('all', 'a'.repeat(17000)); }}"
            ),
        );
        let mut files = Files::default();
        let world = LivingWorld::read(
            &mut files,
            Some(&port().with_plugins(vec![sunk, hoard])),
            &mira(),
            None,
            &both(),
            &morning(),
        )
        .unwrap();

        assert_eq!(
            world.passed_over(),
            [
                "The barge's began failed: it threw Error: it sank",
                "The hoard's began failed: it would keep more than the world holds: \
                 world.storage.all exceeds the JSON string byte limit",
            ]
        );
        assert!(
            !files
                .documents
                .keys()
                .any(|path| path.starts_with("plugins/"))
        );
        assert_eq!(
            files.documents["places/flat.json"]["things"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        assert!(!files.logs.contains_key(JOURNAL));
        assert!(!world.happened_by_itself());
    }

    /// A plugin reaches the world's things only when its manifest says it
    /// puts things there, and then sees and takes only its own: what it
    /// puts is refused at a place the world does not hold, by a name that
    /// breaks the rule, or at a place that holds the most it can.
    #[test]
    fn a_plugin_puts_things_its_manifest_says_it_does_and_sees_and_takes_its_own_alone() {
        let stock = plugin(
            "stock",
            true,
            "export function began() {
                const tried = [];
                const attempt = (call) => {
                    try {
                        tried.push(String(call()));
                    } catch (refusal) {
                        tried.push(refusal.message);
                    }
                };

                attempt(() => world.things.put({place: 'quay', name: 'Crate'}));
                attempt(() => world.things.put({place: 'flat', name: ' '}));
                attempt(() => world.things.put({place: 'flat', name: 'Crate'}));
                attempt(() => world.things.take({place: 'flat', name: 'Teapot'}));
                attempt(() => world.things.take({place: 'flat', name: 'crate'}));

                for (let crate = 1; crate <= 62; crate += 1) {
                    world.things.put({place: 'flat', name: `Crate ${crate}`});
                }

                attempt(() => world.things.put({place: 'flat', name: 'One too many'}));
                attempt(() => JSON.stringify(world.things.list().slice(0, 2)));
                world.storage.set('tried', tried);
            }",
        );
        let unsaid = plugin(
            "gulls",
            false,
            "export function began() { world.things.list(); }",
        );
        let mut files = Files::default();
        let world = LivingWorld::read(
            &mut files,
            Some(&port().with_plugins(vec![stock, unsaid])),
            &mira(),
            None,
            &both(),
            &morning(),
        )
        .unwrap();

        assert_eq!(
            files.documents["plugins/stock.json"]["storage"]["tried"],
            json!([
                "world.things.put puts nothing: there is no place \"quay\" in The Port",
                "world.things.put puts nothing: a name is one line of 1 to 128 characters",
                "undefined",
                "false",
                "true",
                "world.things.put puts nothing: The Flat has room for no more things: it holds 64",
                "[{\"place\":\"flat\",\"name\":\"Crate 1\",\"kind\":\"other\"},\
                 {\"place\":\"flat\",\"name\":\"Crate 2\",\"kind\":\"other\"}]",
            ])
        );
        assert_eq!(
            deeds(&files, 0)[..2],
            [
                (
                    "2026-11-26T09:00:00.000Z".to_owned(),
                    json!({"plugin": "stock"}),
                    "left".to_owned(),
                    Some("Crate".to_owned())
                ),
                (
                    "2026-11-26T09:00:00.000Z".to_owned(),
                    json!({"plugin": "stock"}),
                    "removed".to_owned(),
                    Some("Crate".to_owned())
                ),
            ]
        );
        assert_eq!(
            world.passed_over(),
            [
                "The gulls's began failed: it threw TypeError: world.things.list reaches no things \
                 here: a plugin must say it puts things in her world, with things: true in its \
                 manifest"
            ]
        );
    }

    /// A ring is set for the instant of the call that sets it when it says
    /// an earlier one, is for one living there when it is for anyone, and
    /// replaces the ring of its id; a plugin holds 64, and a 65th is
    /// refused.
    #[test]
    fn a_ring_is_never_set_before_its_calls_instant_and_a_sixty_fifth_is_refused() {
        let clock = plugin(
            "clock",
            false,
            "export function began() {
                const later = Date.parse('2027-01-01T00:00:00.000Z');
                const refused = (ring) => {
                    try {
                        world.rings.set(ring);
                        return 'set';
                    } catch (refusal) {
                        return refusal.message;
                    }
                };

                world.rings.set({id: 'early', at: 0, her: 'juno'});
                world.storage.set('early', world.rings.list()[0]);
                world.storage.set('nobody', refused({id: 'call', at: later, her: 'nobody'}));

                for (let ring = 1; ring < 64; ring += 1) {
                    world.rings.set({id: `ring ${ring}`, at: later + ring});
                }

                world.storage.set('sixty-fifth', refused({id: 'one too many', at: later}));
                world.storage.set('again', refused({id: 'ring 1', at: later + 100}));
            }",
        );
        let mut files = Files::default();

        LivingWorld::read(
            &mut files,
            Some(&port().with_plugins(vec![clock])),
            &mira(),
            None,
            &both(),
            &morning(),
        )
        .unwrap();

        let kept = &files.documents["plugins/clock.json"];
        let refusal = "world.rings.set takes {id, at, her}: an id that is not blank, at in whole \
                       milliseconds since the epoch and, if it has one, her, the id of a \
                       character living there";

        assert_eq!(
            kept["storage"],
            json!({
                "early": {"id": "early", "at": morning().unix_millis(), "her": "juno"},
                "nobody": refusal,
                "sixty-fifth": "world.rings.set sets no more rings: a plugin holds 64 at most",
                "again": "set",
            })
        );

        let rings = kept["rings"].as_array().unwrap();

        assert_eq!(
            rings.len(),
            63,
            "the ring due at the read rang there and was let go"
        );
        assert_eq!(
            rings.last().unwrap(),
            &json!({"id": "ring 1", "at": "2027-01-01T00:00:00.100Z"})
        );
    }
}
