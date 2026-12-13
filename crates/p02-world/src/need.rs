//! The needs every character with needs has, one list, each with everything
//! about it; how strong a need is, in steps, and how quickly it grows, in
//! speeds, two lists beside them; and what a character's package says of
//! her needs, the value of her descriptor's `needs`: how quickly each grows
//! for her, and the needs of her own.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use p02_core::is_one_line;
use p02_shared::Identifier;
use serde_json::Value;

use crate::definition::look;
use crate::kind::{PLAIN_ICON, PLAIN_TINT};

/// As strong as a need gets: a strength is a whole number from 0, nothing,
/// to this.
pub const FULL: u32 = 100_000;

/// How quickly a need may grow for her, in hundredths: 100 is ordinary.
pub(crate) const RATIOS: RangeInclusive<u32> = 25..=400;

/// How quickly a need grows for her when nothing says otherwise.
pub(crate) const ORDINARY: u32 = 100;

/// In how many waking hours a need of a package's own may grow from
/// nothing to full, at the ordinary ratio.
pub(crate) const HOURS: RangeInclusive<u32> = 1..=720;

/// The most needs of her own a package gives her.
const MOST_OWN: usize = 8;

/// The longest a need's name is, the line on how it grows, and a word that
/// eases it, in characters.
const MOST_WORDS: usize = 40;

/// The longest a sentence said to her of a need is, in characters.
const MOST_FEELS: usize = 200;

/// The most words a need of her own is eased by.
const MOST_EASED_BY: usize = 16;

/// A need every character with needs has: its id; its name and how it
/// grows, which the person reads; the icon and the tint it is drawn with,
/// names of the page's own set; how much it moves an hour at the ordinary
/// ratio while she is awake and while she sleeps, falling below zero; and
/// the sentences said to her of it at a little, strong and very strong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Need {
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    pub(crate) grows: &'static str,
    pub(crate) icon: &'static str,
    pub(crate) tint: &'static str,
    pub(crate) awake: i64,
    pub(crate) asleep: i64,
    pub(crate) feels: [&'static str; 3],
}

impl Need {
    pub(crate) const HUNGER: Self = Self {
        id: "hunger",
        name: "Hunger",
        grows: "Gets Hungry",
        icon: "fork",
        tint: "orange",
        awake: 13_000,
        asleep: 6_000,
        feels: [
            "You are a little hungry.",
            "You are hungry.",
            "You are very hungry.",
        ],
    };

    pub(crate) const TIREDNESS: Self = Self {
        id: "tiredness",
        name: "Tiredness",
        grows: "Gets Tired",
        icon: "moon",
        tint: "indigo",
        awake: 5_300,
        asleep: -10_600,
        feels: [
            "You are a little tired.",
            "You are tired.",
            "You are very tired.",
        ],
    };

    pub(crate) const BOREDOM: Self = Self {
        id: "boredom",
        name: "Boredom",
        grows: "Gets Bored",
        icon: "hourglass",
        tint: "teal",
        awake: 15_000,
        asleep: -50_000,
        feels: [
            "You are a little bored.",
            "You are bored.",
            "You are very bored.",
        ],
    };

    pub(crate) const LONELINESS: Self = Self {
        id: "loneliness",
        name: "Loneliness",
        grows: "Gets Lonely",
        icon: "people",
        tint: "blue",
        awake: 4_000,
        asleep: 0,
        feels: [
            "You would like some company.",
            "You feel lonely.",
            "You feel very lonely.",
        ],
    };

    /// Every need every character with needs has, in the order she is told
    /// of them and the person reads them.
    pub(crate) const ALL: [Self; 4] = [
        Self::HUNGER,
        Self::TIREDNESS,
        Self::BOREDOM,
        Self::LONELINESS,
    ];

    /// The need of the list whose id is `id`, none when no need of it is.
    pub(crate) fn listed(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|need| need.id == id)
    }
}

/// How strong a need is, in four steps, each from a strength on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Quiet,
    ALittle,
    Strong,
    VeryStrong,
}

impl Step {
    /// Every step, from the weakest.
    pub const ALL: [Self; 4] = [Self::Quiet, Self::ALittle, Self::Strong, Self::VeryStrong];

    /// The step a need of `strength` is at.
    pub(crate) fn of(strength: u32) -> Self {
        Self::ALL
            .into_iter()
            .rfind(|step| strength >= step.from())
            .unwrap_or(Self::Quiet)
    }

    /// The strength it is from.
    #[must_use]
    pub const fn from(self) -> u32 {
        match self {
            Self::Quiet => 0,
            Self::ALittle => 40_000,
            Self::Strong => 65_000,
            Self::VeryStrong => 85_000,
        }
    }

    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Quiet => "quiet",
            Self::ALittle => "a_little",
            Self::Strong => "strong",
            Self::VeryStrong => "very_strong",
        }
    }

    /// The name a person reads it by.
    #[must_use]
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Quiet => "Quiet",
            Self::ALittle => "A Little",
            Self::Strong => "Strong",
            Self::VeryStrong => "Very Strong",
        }
    }

    /// Which of a need's three sentences is said to her at it: none while
    /// it is quiet.
    pub(crate) fn sentence(self) -> Option<usize> {
        match self {
            Self::Quiet => None,
            Self::ALittle => Some(0),
            Self::Strong => Some(1),
            Self::VeryStrong => Some(2),
        }
    }
}

/// How quickly a need grows for her, as the person chooses it, in four
/// speeds, each a ratio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speed {
    Slowly,
    Normally,
    Quickly,
    VeryQuickly,
}

impl Speed {
    /// Every speed, from the slowest.
    pub const ALL: [Self; 4] = [
        Self::Slowly,
        Self::Normally,
        Self::Quickly,
        Self::VeryQuickly,
    ];

    /// The speed of id `id`, none when no speed is.
    pub(crate) fn named(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|speed| speed.id() == id)
    }

    /// The speed a need growing at `ratio`, in hundredths, is at: the
    /// nearest, the slower of two as near.
    pub(crate) fn of(ratio: u32) -> Self {
        Self::ALL
            .into_iter()
            .min_by_key(|speed| speed.ratio().abs_diff(ratio))
            .unwrap_or(Self::Normally)
    }

    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Slowly => "slowly",
            Self::Normally => "normally",
            Self::Quickly => "quickly",
            Self::VeryQuickly => "very_quickly",
        }
    }

    /// The name a person reads it by.
    #[must_use]
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Slowly => "Slowly",
            Self::Normally => "Normally",
            Self::Quickly => "Quickly",
            Self::VeryQuickly => "Very Quickly",
        }
    }

    /// How quickly a need grows at it, in hundredths of the usual pace.
    pub(crate) const fn ratio(self) -> u32 {
        match self {
            Self::Slowly => 50,
            Self::Normally => ORDINARY,
            Self::Quickly => 150,
            Self::VeryQuickly => 200,
        }
    }
}

/// A need she has, by what moves it: one of the list's, or one of her
/// package's own, which grows from nothing to full in `hours` waking hours
/// at the ordinary ratio, and not at all while she sleeps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Growth {
    Listed(Need),
    Own { id: Identifier, hours: u32 },
}

impl Growth {
    pub(crate) fn id(&self) -> &str {
        match self {
            Self::Listed(need) => need.id,
            Self::Own { id, .. } => id.as_str(),
        }
    }

    /// How much it moves an hour at the ordinary ratio while she is awake,
    /// or asleep: below zero, it falls.
    pub(crate) fn rate(&self, asleep: bool) -> i64 {
        match self {
            Self::Listed(need) if asleep => need.asleep,
            Self::Listed(need) => need.awake,
            Self::Own { .. } if asleep => 0,
            Self::Own { hours, .. } => i64::from(FULL / hours),
        }
    }
}

/// What a character's package says of her needs: how quickly each grows
/// for her, in hundredths, by need id, any it does not name ordinary; and
/// the needs of her own, in its order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeedsDefinition {
    ratios: BTreeMap<Identifier, u32>,
    own: Vec<OwnNeed>,
}

/// A need of a character's own, as her package gives it: its id; its name
/// and how it grows, which the person reads; the icon and the tint it is
/// drawn with when the package names them; in how many waking hours it
/// grows full; the sentences said to her of it at a little, strong and very
/// strong; and the words that ease it, held by the name of what she uses or
/// starts doing.
#[derive(Clone, Debug, PartialEq, Eq)]
struct OwnNeed {
    id: Identifier,
    name: String,
    grows: String,
    icon: Option<String>,
    tint: Option<String>,
    hours: u32,
    feels: [String; 3],
    eased_by: Vec<String>,
}

/// A need as the person reads it and as it is said to her: its name, how it
/// grows, its icon and tint, and its three sentences.
pub(crate) struct Described<'a> {
    pub(crate) name: &'a str,
    pub(crate) grows: &'a str,
    pub(crate) icon: &'a str,
    pub(crate) tint: &'a str,
    pub(crate) feels: [&'a str; 3],
}

/// The first rule a package's needs break, in the order they are checked,
/// naming the member.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NeedsDefinitionError {
    #[error("needs must be an object")]
    NotAnObject,
    #[error("needs.own must be an array of {MOST_OWN} needs at most")]
    InvalidOwn,
    #[error("needs.own[{0}] must be an object")]
    OwnNotAnObject(usize),
    #[error(
        "needs.own[{0}].id must be an identifier: a letter, then letters, numbers, dots, \
         underscores or hyphens, 128 at most"
    )]
    InvalidOwnId(usize),
    #[error("needs.own[{need}].id \"{id}\" is the id of a need she has already")]
    OwnIdTaken { need: usize, id: Identifier },
    #[error(
        "needs.own[{need}].{key} must be one line of 1 to {MOST_WORDS} characters with no blank \
         space at either end"
    )]
    InvalidOwnWords { need: usize, key: &'static str },
    #[error("needs.own[{need}].{key} must be a name that is not blank")]
    InvalidOwnLook { need: usize, key: &'static str },
    #[error("needs.own[{0}].hours must be a whole number from 1 to 720")]
    InvalidHours(usize),
    #[error(
        "needs.own[{0}].feels must be three sentences, each one line of 1 to {MOST_FEELS} \
         characters with no blank space at either end"
    )]
    InvalidFeels(usize),
    #[error(
        "needs.own[{0}].easedBy must be an array of 1 to {MOST_EASED_BY} words, each one line of \
         1 to {MOST_WORDS} characters with no blank space at either end"
    )]
    InvalidEasedBy(usize),
    #[error("needs.ratios must be an object keyed by need id")]
    RatiosNotAnObject,
    #[error("needs.ratios key \"{0}\" names no need she has")]
    UnknownRatio(String),
    #[error("needs.ratios[\"{0}\"] must be a number from 0.25 to 4")]
    InvalidRatio(String),
}

impl NeedsDefinitionError {
    /// The rule broken, in plain words, for a person who chose the file
    /// rather than wrote it.
    #[must_use]
    pub fn plainly(&self) -> &'static str {
        match self {
            Self::NotAnObject
            | Self::InvalidOwn
            | Self::OwnNotAnObject(_)
            | Self::RatiosNotAnObject => {
                "This file gives the character's needs in a way the app cannot read."
            }
            Self::InvalidOwnId(_) => {
                "This file does not give a need of the character's own an id the app can use."
            }
            Self::OwnIdTaken { .. } => "This file gives two of the character's needs the same id.",
            Self::InvalidOwnWords { .. } => {
                "This file does not give a need of the character's own a short one-line name and \
                 a short line on how it grows."
            }
            Self::InvalidOwnLook { .. } => {
                "This file gives a need of the character's own a blank icon or tint."
            }
            Self::InvalidHours(_) => {
                "This file does not say in how many hours, from 1 to 720, a need of the \
                 character's own grows."
            }
            Self::InvalidFeels(_) => {
                "This file does not give a need of the character's own three one-line sentences \
                 on how it feels."
            }
            Self::InvalidEasedBy(_) => {
                "This file does not give a need of the character's own from 1 to 16 words for \
                 what eases it."
            }
            Self::UnknownRatio(_) => {
                "This file says how quickly a need grows that the character does not have."
            }
            Self::InvalidRatio(_) => {
                "This file says a need of the character's grows more slowly than a quarter of \
                 the usual pace, or more quickly than four times it."
            }
        }
    }
}

impl NeedsDefinition {
    /// Reads `value`, a descriptor's `needs`. What it holds that needs do
    /// not know is not read.
    ///
    /// # Errors
    ///
    /// [`NeedsDefinitionError`] naming the first rule `value` breaks.
    pub fn from_value(value: &Value) -> Result<Self, NeedsDefinitionError> {
        let needs = value.as_object().ok_or(NeedsDefinitionError::NotAnObject)?;
        let mut own: Vec<OwnNeed> = Vec::new();

        if let Some(entries) = needs.get("own") {
            let entries = entries
                .as_array()
                .filter(|entries| entries.len() <= MOST_OWN)
                .ok_or(NeedsDefinitionError::InvalidOwn)?;

            for (index, entry) in entries.iter().enumerate() {
                let need = OwnNeed::read(index, entry, &own)?;

                own.push(need);
            }
        }

        let ratios = match needs.get("ratios") {
            None => BTreeMap::new(),
            Some(ratios) => ratios
                .as_object()
                .ok_or(NeedsDefinitionError::RatiosNotAnObject)?
                .iter()
                .map(|(key, ratio)| {
                    let need = Identifier::new(key)
                        .ok()
                        .filter(|id| {
                            Need::listed(id.as_str()).is_some()
                                || own.iter().any(|need| need.id == *id)
                        })
                        .ok_or_else(|| NeedsDefinitionError::UnknownRatio(key.clone()))?;
                    let ratio = ratio
                        .as_f64()
                        .filter(|ratio| (0.25..=4.0).contains(ratio))
                        .ok_or_else(|| NeedsDefinitionError::InvalidRatio(key.clone()))?;

                    Ok((need, hundredths(ratio)))
                })
                .collect::<Result<_, _>>()?,
        };

        Ok(Self { ratios, own })
    }

    /// Each need she has, the list's in its order and then her own in her
    /// package's, with how quickly her package says it grows for her.
    pub(crate) fn needs(&self) -> impl Iterator<Item = (Growth, u32)> + '_ {
        let ratio = |id: &str| {
            self.ratios
                .iter()
                .find(|(need, _)| need.as_str() == id)
                .map_or(ORDINARY, |(_, ratio)| *ratio)
        };

        Need::ALL
            .into_iter()
            .map(move |need| (Growth::Listed(need), ratio(need.id)))
            .chain(self.own.iter().map(move |need| {
                (
                    Growth::Own {
                        id: need.id.clone(),
                        hours: need.hours,
                    },
                    ratio(need.id.as_str()),
                )
            }))
    }

    /// The need `growth` as the person reads it and as it is said to her:
    /// none for a need of her own this package does not give.
    pub(crate) fn described(&self, growth: &Growth) -> Option<Described<'_>> {
        match growth {
            Growth::Listed(need) => Some(Described {
                name: need.name,
                grows: need.grows,
                icon: need.icon,
                tint: need.tint,
                feels: need.feels,
            }),
            Growth::Own { id, .. } => self.own_need(id.as_str()).map(|need| Described {
                name: &need.name,
                grows: &need.grows,
                icon: need.icon.as_deref().unwrap_or(PLAIN_ICON),
                tint: need.tint.as_deref().unwrap_or(PLAIN_TINT),
                feels: [&need.feels[0], &need.feels[1], &need.feels[2]],
            }),
        }
    }

    /// Whether `name`, of what she uses or starts doing, holds a word the
    /// need of her own of id `id` is eased by, in any case.
    pub(crate) fn eases(&self, id: &str, name: &str) -> bool {
        let name = name.to_lowercase();

        self.own_need(id).is_some_and(|need| {
            need.eased_by
                .iter()
                .any(|word| name.contains(&word.to_lowercase()))
        })
    }

    fn own_need(&self, id: &str) -> Option<&OwnNeed> {
        self.own.iter().find(|need| need.id.as_str() == id)
    }
}

impl OwnNeed {
    /// The need `entry` gives, her package's need `index` of her own, after
    /// `earlier`.
    fn read(index: usize, entry: &Value, earlier: &[Self]) -> Result<Self, NeedsDefinitionError> {
        let need = entry
            .as_object()
            .ok_or(NeedsDefinitionError::OwnNotAnObject(index))?;
        let id = need
            .get("id")
            .and_then(Value::as_str)
            .and_then(|id| Identifier::new(id).ok())
            .ok_or(NeedsDefinitionError::InvalidOwnId(index))?;

        if Need::listed(id.as_str()).is_some() || earlier.iter().any(|other| other.id == id) {
            return Err(NeedsDefinitionError::OwnIdTaken { need: index, id });
        }

        let words = |key| {
            line(need.get(key), MOST_WORDS)
                .ok_or(NeedsDefinitionError::InvalidOwnWords { need: index, key })
        };
        let (name, grows) = (words("name")?, words("grows")?);
        let looked = |key| {
            look(need, key).map_err(|key| NeedsDefinitionError::InvalidOwnLook { need: index, key })
        };
        let (icon, tint) = (looked("icon")?, looked("tint")?);
        let hours = need
            .get("hours")
            .and_then(Value::as_u64)
            .and_then(|hours| u32::try_from(hours).ok())
            .filter(|hours| HOURS.contains(hours))
            .ok_or(NeedsDefinitionError::InvalidHours(index))?;
        let feels = lines(need.get("feels"), MOST_FEELS)
            .and_then(|feels| <[String; 3]>::try_from(feels).ok())
            .ok_or(NeedsDefinitionError::InvalidFeels(index))?;
        let eased_by = lines(need.get("easedBy"), MOST_WORDS)
            .filter(|words| (1..=MOST_EASED_BY).contains(&words.len()))
            .ok_or(NeedsDefinitionError::InvalidEasedBy(index))?;

        Ok(Self {
            id,
            name,
            grows,
            icon,
            tint,
            hours,
            feels,
            eased_by,
        })
    }
}

/// `value` as one line of 1 to `most` characters with no blank space at
/// either end.
fn line(value: Option<&Value>, most: usize) -> Option<String> {
    value
        .and_then(Value::as_str)
        .filter(|text| is_one_line(text, most))
        .map(str::to_owned)
}

/// `value` as an array of lines, each as [`line`] reads one.
fn lines(value: Option<&Value>, most: usize) -> Option<Vec<String>> {
    value?
        .as_array()?
        .iter()
        .map(|entry| line(Some(entry), most))
        .collect()
}

/// A ratio from 0.25 to 4, in the hundredths it is kept in.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a number from 0.25 to 4 is from 25 to 400 hundredths"
)]
fn hundredths(ratio: f64) -> u32 {
    (ratio * 100.0).round() as u32
}
