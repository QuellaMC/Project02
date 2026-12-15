//! Her body, as arithmetic: where a character living in a world is and
//! since when, what she is doing, whether she sleeps, and how her needs
//! stand, as her world keeps them; how each changes with what happens to
//! her; and what happens to her by itself. Nothing here reads a file or a
//! clock: every instant is handed in, and every number is whole.
//!
//! Between two things that happen to her, a need's strength is a straight
//! line from its strength at the instant her needs were last brought to,
//! moving by its rate an hour, times her ratio for it when it grows, held
//! within nothing and full. It is worked out when it is read, rounded once,
//! so nothing drifts however often it is read; a clock that went back
//! counts as no time gone by.

use p02_core::{SpeakerName, Timestamp};
use p02_shared::Identifier;
use serde::{Deserialize, Serialize, Serializer};
use serde_json::{Map, Value};

use crate::kind::Kind;
use crate::living::{Deed, NeedsError};
use crate::need::{FULL, Growth, HOURS, Need, NeedsDefinition, ORDINARY, RATIOS, Speed, Step};

/// An hour in milliseconds, times the hundredths a ratio is kept in: a
/// strength moves by its pace times the milliseconds gone by, over this.
const HOUR_IN_HUNDREDTHS: i128 = 3_600_000 * 100;

/// A character of a world, as it keeps her: the place she is in and since
/// when, what she is doing, whether she sleeps, and her needs; and, while
/// she lives there no longer, since when.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Resident {
    pub place: Identifier,
    pub since: Timestamp,
    /// What she said she started doing: none while she is doing nothing she
    /// named.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doing: Option<Doing>,
    /// Whether she sleeps: none until she first sleeps, when she is awake
    /// and nobody knows since when.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sleep: Option<Sleep>,
    #[serde(skip_serializing_if = "Option::is_none")]
    needs: Option<Needs>,
    /// Since when she has lived there no longer: none while she lives
    /// there.
    #[serde(skip_serializing_if = "Option::is_none")]
    away: Option<Timestamp>,
}

/// What she said she started doing, in her words, one line of 1 to 128
/// characters, and since when.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Doing {
    pub what: String,
    pub since: Timestamp,
}

/// Whether she is asleep, and since when she has been asleep, or up.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sleep {
    pub asleep: bool,
    pub since: Timestamp,
}

/// Her needs as they stand at an instant: whether the person has them on,
/// and each need she has, the list's in its order and then her own in her
/// package's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeedsNow {
    pub on: bool,
    pub needs: Vec<NeedNow>,
}

/// A need of hers as it stands at an instant: its id; its name, how it
/// grows, and the icon and the tint it is drawn with, as the person reads
/// it; its strength, from 0 to 100000, and the step that is; the speed it
/// grows at for her; and the sentence said to her of it at that step, none
/// while it is quiet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeedNow {
    pub id: String,
    pub name: String,
    pub grows: String,
    pub icon: String,
    pub tint: String,
    pub strength: u32,
    pub step: Step,
    pub speed: Speed,
    pub feels: Option<String>,
}

/// What eases her needs: something she does in her world.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Relief<'a> {
    /// She used a thing of a kind, by its name.
    Used(Kind, &'a str),
    /// She said what she starts doing.
    Started(&'a str),
}

/// Her needs as her world keeps them: whether the person has them on, the
/// instant their strengths are at, and each need she has with its strength
/// then and how quickly it grows for her, in her package's order.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Needs {
    on: bool,
    as_of: Timestamp,
    levels: Vec<Level>,
}

/// A need she has, its strength at the instant her needs are at, and how
/// quickly it grows for her, in hundredths.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Level {
    growth: Growth,
    strength: u32,
    ratio: u32,
}

/// A level as `world.json` keeps it, under its need's id: a need of her
/// package's own keeps its hours, so that the record alone says how every
/// strength moves.
#[derive(Serialize, Deserialize)]
struct KeptLevel {
    strength: u32,
    ratio: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hours: Option<u32>,
}

/// Levels as `world.json` keeps them: by their needs' ids, in their order.
struct KeptLevels<'a>(&'a [Level]);

impl Resident {
    /// She comes to live at `place` at `at`: awake, doing nothing she
    /// named, with no needs until her package's are made.
    pub(crate) fn new(place: Identifier, at: &Timestamp) -> Self {
        Self {
            place,
            since: at.clone(),
            doing: None,
            sleep: None,
            needs: None,
            away: None,
        }
    }

    /// The character `character` as `entry` keeps her, read forgivingly:
    /// none when where she is does not read; what she is doing, her sleep,
    /// her needs or one of them, or since when she has lived there no
    /// longer, that does not read is passed over and said, and she keeps
    /// the rest.
    pub(crate) fn read(
        character: &str,
        entry: &Value,
        passed_over: &mut Vec<String>,
    ) -> Option<Self> {
        #[derive(Deserialize)]
        struct Whereabouts {
            place: Identifier,
            since: Timestamp,
        }

        let Whereabouts { place, since } = Whereabouts::deserialize(entry).ok()?;
        let doing = entry.get("doing").and_then(|doing| {
            said(
                Doing::deserialize(doing)
                    .ok()
                    .filter(|doing| SpeakerName::new(&doing.what).is_ok()),
                passed_over,
                || format!("what \"{character}\" is doing in the world does not read, and was passed over"),
            )
        });
        let sleep = entry.get("sleep").and_then(|sleep| {
            said(Sleep::deserialize(sleep).ok(), passed_over, || {
                format!(
                    "whether \"{character}\" sleeps in the world does not read, and was passed over"
                )
            })
        });
        let needs = entry
            .get("needs")
            .and_then(|needs| Needs::read(character, needs, passed_over));
        let away = entry.get("away").and_then(|away| {
            said(Timestamp::deserialize(away).ok(), passed_over, || {
                format!(
                    "since when \"{character}\" has lived elsewhere does not read, and was passed \
                     over"
                )
            })
        });

        Some(Self {
            place,
            since,
            doing,
            sleep,
            needs,
            away,
        })
    }

    pub(crate) fn is_asleep(&self) -> bool {
        self.slept().is_some()
    }

    pub(crate) fn lives_there(&self) -> bool {
        self.away.is_none()
    }

    /// She lives there no longer from `at` on: her record stands as it is
    /// until she lives there again. Whether she lived there until then.
    pub(crate) fn moved_out(&mut self, at: &Timestamp) -> bool {
        let lived = self.lives_there();

        if lived {
            self.away = Some(at.clone());
        }

        lived
    }

    /// She lives there again from `at` on, where she was and with her body
    /// as it was: each of her instants moves on by the time she was away,
    /// so that none of it counts. Whether she was away.
    pub(crate) fn returned(&mut self, at: &Timestamp) -> bool {
        let Some(away) = self.away.take() else {
            return false;
        };
        let gone = (at.unix_millis() - away.unix_millis()).max(0);
        let moved = |instant: &mut Timestamp| {
            if let Some(later) = Timestamp::from_unix_millis(instant.unix_millis() + gone) {
                *instant = later;
            }
        };

        moved(&mut self.since);

        if let Some(doing) = &mut self.doing {
            moved(&mut doing.since);
        }

        if let Some(sleep) = &mut self.sleep {
            moved(&mut sleep.since);
        }

        if let Some(needs) = &mut self.needs {
            moved(&mut needs.as_of);
        }

        true
    }

    /// Since when she has been asleep: none while she is awake.
    fn slept(&self) -> Option<&Timestamp> {
        self.sleep
            .as_ref()
            .filter(|sleep| sleep.asleep)
            .map(|sleep| &sleep.since)
    }

    /// She goes to `place` at `at`: what she was doing is over.
    pub(crate) fn went(&mut self, place: Identifier, at: &Timestamp) {
        self.place = place;
        self.since = at.clone();
        self.doing = None;
    }

    /// She starts doing `what` at `at`, in her words.
    pub(crate) fn started(&mut self, what: &str, at: &Timestamp) {
        self.doing = Some(Doing {
            what: what.to_owned(),
            since: at.clone(),
        });
    }

    /// She falls asleep at `at`, her needs brought to it first: what she
    /// was doing is over. Whether she was awake.
    pub(crate) fn fell_asleep(&mut self, at: &Timestamp) -> bool {
        if self.is_asleep() {
            return false;
        }

        if let Some(needs) = &mut self.needs {
            needs.brought_to(false, at);
        }

        self.sleep = Some(Sleep {
            asleep: true,
            since: at.clone(),
        });
        self.doing = None;
        true
    }

    /// She wakes at `at`, her needs brought to it first. Whether she was
    /// asleep.
    pub(crate) fn woke(&mut self, at: &Timestamp) -> bool {
        if !self.is_asleep() {
            return false;
        }

        if let Some(needs) = &mut self.needs {
            needs.brought_to(true, at);
        }

        self.sleep = Some(Sleep {
            asleep: false,
            since: at.clone(),
        });
        true
    }

    /// What happens to her by itself until `now`, worked through in order,
    /// each at its own instant: asleep, she wakes once she has slept a full
    /// rest, however tired she went to sleep, with needs or without, on or
    /// off, so that every sleep ends by itself; awake, she falls asleep the
    /// instant her tiredness is full, only while she has needs and they are
    /// on.
    pub(crate) fn lived_until(&mut self, now: &Timestamp) -> Vec<(Timestamp, Deed)> {
        let mut happened = Vec::new();

        while let Some(at) = self.turns().filter(|at| at <= now) {
            let deed = if self.is_asleep() {
                self.woke(&at);
                Deed::WokeUp
            } else {
                self.fell_asleep(&at);
                Deed::FellAsleep
            };

            happened.push((at, deed));
        }

        happened
    }

    /// The instant the next thing happens to her by itself: asleep, she has
    /// slept a full rest; awake, her tiredness is full, none while she has
    /// no needs or has them off.
    fn turns(&self) -> Option<Timestamp> {
        match self.slept() {
            Some(slept) => rested(slept),
            None => self.needs.as_ref()?.worn_out(),
        }
    }

    /// Her needs eased at `at` by what `relief` brings down of each, a need
    /// of her own by the words `package` gives it, every strength brought to
    /// `at` first. Nothing eases while her needs are off. Whether any did.
    pub(crate) fn eased(
        &mut self,
        relief: Relief<'_>,
        package: Option<&NeedsDefinition>,
        at: &Timestamp,
    ) -> bool {
        let asleep = self.is_asleep();
        let Some(needs) = self.needs.as_mut().filter(|needs| needs.on) else {
            return false;
        };
        let eases: Vec<u32> = needs
            .levels
            .iter()
            .map(|level| relief.of(&level.growth, package))
            .collect();

        if eases.iter().all(|by| *by == 0) {
            return false;
        }

        needs.brought_to(asleep, at);

        for (level, by) in needs.levels.iter_mut().zip(eases) {
            level.strength = level.strength.saturating_sub(by);
        }

        true
    }

    /// Her needs made to agree with what her package says of them,
    /// `package`, at `at`: let go when it says she has none; made, every
    /// strength at nothing and every ratio her package's, when she has none
    /// kept; else, every strength brought to `at` first, a need she has and
    /// no level for begins at nothing with her package's ratio, a level for
    /// a need she no longer has is let go, and a need of her own takes her
    /// package's hours. A ratio kept stays. Whether they changed.
    pub(crate) fn agree(&mut self, package: Option<&NeedsDefinition>, at: &Timestamp) -> bool {
        let asleep = self.is_asleep();
        let Some(package) = package else {
            return self.needs.take().is_some();
        };

        if let Some(needs) = &mut self.needs {
            return needs.agree(package, asleep, at);
        }

        self.needs = Some(Needs {
            on: true,
            as_of: at.clone(),
            levels: package
                .needs()
                .map(|(growth, ratio)| Level {
                    growth,
                    strength: 0,
                    ratio,
                })
                .collect(),
        });
        true
    }

    /// Her needs as they stand at `at`, each named as `package` names it:
    /// none when she has none.
    pub(crate) fn needs_at(&self, package: &NeedsDefinition, at: &Timestamp) -> Option<NeedsNow> {
        let needs = self.needs.as_ref()?;
        let asleep = self.is_asleep();

        Some(NeedsNow {
            on: needs.on,
            needs: needs
                .levels
                .iter()
                .filter_map(|level| {
                    let described = package.described(&level.growth)?;
                    let strength = needs.strength(level, asleep, at);
                    let step = Step::of(strength);

                    Some(NeedNow {
                        id: level.growth.id().to_owned(),
                        name: described.name.to_owned(),
                        grows: described.grows.to_owned(),
                        icon: described.icon.to_owned(),
                        tint: described.tint.to_owned(),
                        strength,
                        step,
                        speed: Speed::of(level.ratio),
                        feels: step
                            .sentence()
                            .map(|sentence| described.feels[sentence].to_owned()),
                    })
                })
                .collect(),
        })
    }

    /// The person switches her needs on or off at `at`, every strength
    /// brought to it first: off, they stand still, and on, they go on from
    /// there. Whether it changed anything.
    pub(crate) fn switched(&mut self, on: bool, at: &Timestamp) -> Result<bool, NeedsError> {
        let asleep = self.is_asleep();
        let needs = self.needs.as_mut().ok_or(NeedsError::NoNeeds)?;

        if needs.on == on {
            return Ok(false);
        }

        needs.brought_to(asleep, at);
        needs.on = on;
        Ok(true)
    }

    /// The person sets the speed the need of id `need` grows at for her, the
    /// speed of id `speed`, at `at`, every strength brought to it first.
    pub(crate) fn set_speed(
        &mut self,
        need: &str,
        speed: &str,
        at: &Timestamp,
    ) -> Result<(), NeedsError> {
        let asleep = self.is_asleep();
        let needs = self.needs.as_mut().ok_or(NeedsError::NoNeeds)?;
        let level = needs
            .levels
            .iter()
            .position(|level| level.growth.id() == need)
            .ok_or_else(|| NeedsError::NoNeed {
                need: need.to_owned(),
            })?;
        let speed = Speed::named(speed).ok_or_else(|| NeedsError::NoSpeed {
            speed: speed.to_owned(),
        })?;

        needs.brought_to(asleep, at);
        needs.levels[level].ratio = speed.ratio();
        Ok(())
    }
}

impl Relief<'_> {
    /// How far it brings down the need `growth`, `FULL` taking it to
    /// nothing: a need of her own as far as that when the name of what she
    /// used or started holds a word `package` says eases it.
    fn of(self, growth: &Growth, package: Option<&NeedsDefinition>) -> u32 {
        match (self, growth) {
            (Self::Used(kind, _), Growth::Listed(need)) if *need == Need::HUNGER => kind.sates(),
            (Self::Used(_, name) | Self::Started(name), Growth::Own { id, .. })
                if package.is_some_and(|package| package.eases(id.as_str(), name)) =>
            {
                FULL
            }
            _ => 0,
        }
    }
}

impl Needs {
    /// Her needs as `value` keeps them, read forgivingly: none when they do
    /// not read, and a need that does not read passed over, each said; the
    /// level of a need of the list's that the list no longer has is let go.
    fn read(character: &str, value: &Value, passed_over: &mut Vec<String>) -> Option<Self> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Kept {
            on: bool,
            as_of: Timestamp,
            levels: Map<String, Value>,
        }

        let kept = said(Kept::deserialize(value).ok(), passed_over, || {
            format!("the needs of \"{character}\" in the world do not read, and were passed over")
        })?;
        let levels = kept
            .levels
            .iter()
            .filter(|(need, level)| Need::listed(need).is_some() || level.get("hours").is_some())
            .filter_map(|(need, level)| {
                said(Level::read(need, level), passed_over, || {
                    format!(
                        "the need \"{need}\" of \"{character}\" in the world does not read, and \
                         was passed over"
                    )
                })
            })
            .collect();

        Some(Self {
            on: kept.on,
            as_of: kept.as_of,
            levels,
        })
    }

    /// How long after the instant they are at `at` is, in milliseconds:
    /// none when it is before.
    fn since(&self, at: &Timestamp) -> i128 {
        (i128::from(at.unix_millis()) - i128::from(self.as_of.unix_millis())).max(0)
    }

    /// The strength of `level` at `at`, she awake, or asleep, all the while
    /// since the instant they are at: as it was while they are off.
    fn strength(&self, level: &Level, asleep: bool, at: &Timestamp) -> u32 {
        if self.on {
            level.after(asleep, self.since(at))
        } else {
            level.strength
        }
    }

    /// Every strength brought to `at`, she awake, or asleep, all the while
    /// since the instant they are at, and `at` the instant they are at.
    fn brought_to(&mut self, asleep: bool, at: &Timestamp) {
        if self.on {
            let millis = self.since(at);

            for level in &mut self.levels {
                level.strength = level.after(asleep, millis);
            }
        }

        self.as_of = at.clone();
    }

    /// The instant her tiredness is full, she awake all the while from the
    /// instant they are at: none while they are off, or she has no
    /// tiredness.
    fn worn_out(&self) -> Option<Timestamp> {
        if !self.on {
            return None;
        }

        let tiredness = self
            .levels
            .iter()
            .find(|level| level.growth == Growth::Listed(Need::TIREDNESS))?;

        reached(
            &self.as_of,
            FULL.saturating_sub(tiredness.strength),
            tiredness.pace(false),
        )
    }

    /// Each need she has and no level for, as `package` says, begins at
    /// nothing with its ratio; a level for a need she no longer has is let
    /// go; and a need of her own takes her package's hours: every strength
    /// brought to `at` first, she awake or asleep. Whether they changed.
    fn agree(&mut self, package: &NeedsDefinition, asleep: bool, at: &Timestamp) -> bool {
        let wanted: Vec<(Growth, u32)> = package.needs().collect();
        let agrees = self.levels.len() == wanted.len()
            && self
                .levels
                .iter()
                .zip(&wanted)
                .all(|(level, (growth, _))| level.growth == *growth);

        if agrees {
            return false;
        }

        self.brought_to(asleep, at);

        let kept = std::mem::take(&mut self.levels);

        self.levels = wanted
            .into_iter()
            .map(|(growth, ratio)| {
                match kept.iter().find(|level| level.growth.id() == growth.id()) {
                    Some(level) => Level {
                        growth,
                        strength: level.strength,
                        ratio: level.ratio,
                    },
                    None => Level {
                        growth,
                        strength: 0,
                        ratio,
                    },
                }
            })
            .collect();
        true
    }
}

impl Level {
    /// The level of the need of id `need` that `value` keeps: none unless
    /// its strength is from nothing to full, its ratio within what a ratio
    /// may be, and it keeps hours of 1 to 720 exactly when its need is none
    /// of the list's.
    fn read(need: &str, value: &Value) -> Option<Self> {
        let KeptLevel {
            strength,
            ratio,
            hours,
        } = KeptLevel::deserialize(value).ok()?;
        let growth = match (Need::listed(need), hours) {
            (Some(listed), None) => Growth::Listed(listed),
            (None, Some(hours)) if HOURS.contains(&hours) => Growth::Own {
                id: Identifier::new(need).ok()?,
                hours,
            },
            _ => return None,
        };

        (strength <= FULL && RATIOS.contains(&ratio)).then_some(Self {
            growth,
            strength,
            ratio,
        })
    }

    /// How much it moves an hour while she is awake, or asleep, in
    /// hundredths: its rate times her ratio when it grows, and its rate as
    /// it is when it falls.
    fn pace(&self, asleep: bool) -> i128 {
        let rate = i128::from(self.growth.rate(asleep));

        if rate > 0 {
            rate * i128::from(self.ratio)
        } else {
            rate * i128::from(ORDINARY)
        }
    }

    /// Its strength `millis` milliseconds after the instant it is at, she
    /// awake, or asleep, all the while: rounded once, toward where it was,
    /// so that it reaches an end the instant its line does, and held within
    /// nothing and full.
    fn after(&self, asleep: bool, millis: i128) -> u32 {
        let moved = self.pace(asleep) * millis / HOUR_IN_HUNDREDTHS;
        let strength = (i128::from(self.strength) + moved).clamp(0, i128::from(FULL));

        u32::try_from(strength).expect("a strength held within nothing and full is a u32")
    }
}

/// The instant one asleep since `slept` has slept a full rest: as long as
/// full tiredness takes to be gone at the pace it falls while she sleeps,
/// which no ratio changes, so a rest is as long for every character.
fn rested(slept: &Timestamp) -> Option<Timestamp> {
    reached(
        slept,
        FULL,
        i128::from(Need::TIREDNESS.asleep) * i128::from(ORDINARY),
    )
}

/// The instant a strength that moves by `pace` an hour, in hundredths, has
/// moved by `distance` since `from`: rounded up, so that it has gone all the
/// way by then. None past the last instant a timestamp holds.
fn reached(from: &Timestamp, distance: u32, pace: i128) -> Option<Timestamp> {
    let millis =
        (u128::from(distance) * HOUR_IN_HUNDREDTHS.unsigned_abs()).div_ceil(pace.unsigned_abs());

    Timestamp::from_unix_millis(
        i64::try_from(millis)
            .ok()?
            .checked_add(from.unix_millis())?,
    )
}

impl Serialize for Needs {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Kept<'a> {
            on: bool,
            as_of: &'a Timestamp,
            levels: KeptLevels<'a>,
        }

        Kept {
            on: self.on,
            as_of: &self.as_of,
            levels: KeptLevels(&self.levels),
        }
        .serialize(serializer)
    }
}

impl Serialize for KeptLevels<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.0.iter().map(|level| {
            (
                level.growth.id(),
                KeptLevel {
                    strength: level.strength,
                    ratio: level.ratio,
                    hours: match level.growth {
                        Growth::Listed(_) => None,
                        Growth::Own { hours, .. } => Some(hours),
                    },
                },
            )
        }))
    }
}

/// `read`, or, when it is none, `unread` said among what was passed over.
fn said<T>(
    read: Option<T>,
    passed_over: &mut Vec<String>,
    unread: impl FnOnce() -> String,
) -> Option<T> {
    if read.is_none() {
        passed_over.push(unread());
    }

    read
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn at(moment: &str) -> Timestamp {
        Timestamp::new(moment).unwrap()
    }

    /// What Mira's package says of her needs: hunger grows half again as
    /// quickly for her, and she has a sweet tooth of her own, which grows
    /// twice as quickly as its twelve hours say.
    fn package() -> NeedsDefinition {
        NeedsDefinition::from_value(&json!({
            "ratios": {"hunger": 1.5, "sweet-tooth": 2},
            "own": [{
                "id": "sweet-tooth",
                "name": "Sweet Tooth",
                "grows": "Craves Sweets",
                "hours": 12,
                "feels": [
                    "You would like something sweet.",
                    "You want something sweet.",
                    "You are craving something sweet.",
                ],
                "easedBy": ["cake"],
            }],
        }))
        .unwrap()
    }

    /// Mira, who came to live at the flat at `since`, her needs made then.
    fn mira(since: &Timestamp) -> Resident {
        let mut mira = Resident::new(Identifier::new("flat").unwrap(), since);

        mira.agree(Some(&package()), since);
        mira
    }

    /// Each of her needs at `at`: its id, its strength, and the sentence
    /// said to her of it.
    fn felt(her: &Resident, at: &Timestamp) -> Vec<(String, u32, Option<String>)> {
        her.needs_at(&package(), at)
            .unwrap()
            .needs
            .into_iter()
            .map(|need| (need.id, need.strength, need.feels))
            .collect()
    }

    fn need(id: &str, strength: u32, feels: Option<&str>) -> (String, u32, Option<String>) {
        (id.to_owned(), strength, feels.map(str::to_owned))
    }

    #[test]
    fn a_strength_is_a_straight_line_by_its_rate_and_her_ratio_awake_and_asleep_held_within_its_ends()
     {
        let morning = at("2026-12-07T08:00:00.000Z");
        let mut her = mira(&morning);
        let eleven = at("2026-12-07T11:00:00.000Z");

        assert_eq!(
            her.needs_at(&package(), &eleven),
            Some(NeedsNow {
                on: true,
                needs: vec![
                    NeedNow {
                        id: "hunger".to_owned(),
                        name: "Hunger".to_owned(),
                        grows: "Gets Hungry".to_owned(),
                        icon: "fork".to_owned(),
                        tint: "orange".to_owned(),
                        strength: 58_500,
                        step: Step::ALittle,
                        speed: Speed::Quickly,
                        feels: Some("You are a little hungry.".to_owned()),
                    },
                    NeedNow {
                        id: "tiredness".to_owned(),
                        name: "Tiredness".to_owned(),
                        grows: "Gets Tired".to_owned(),
                        icon: "moon".to_owned(),
                        tint: "indigo".to_owned(),
                        strength: 15_900,
                        step: Step::Quiet,
                        speed: Speed::Normally,
                        feels: None,
                    },
                    NeedNow {
                        id: "sweet-tooth".to_owned(),
                        name: "Sweet Tooth".to_owned(),
                        grows: "Craves Sweets".to_owned(),
                        icon: "grid".to_owned(),
                        tint: "gray".to_owned(),
                        strength: 49_998,
                        step: Step::ALittle,
                        speed: Speed::VeryQuickly,
                        feels: Some("You would like something sweet.".to_owned()),
                    },
                ],
            })
        );

        her.fell_asleep(&eleven);

        let asleep = [
            need("hunger", 76_500, Some("You are hungry.")),
            need("tiredness", 0, None),
            need(
                "sweet-tooth",
                49_998,
                Some("You would like something sweet."),
            ),
        ];
        let one = at("2026-12-07T13:00:00.000Z");

        assert_eq!(felt(&her, &one), asleep);
        assert_eq!(
            felt(&her, &at("2026-12-07T10:00:00.000Z")),
            felt(&her, &eleven),
            "a clock that went back is no time gone by"
        );

        her.woke(&one);
        assert_eq!(
            felt(&her, &at("2026-12-07T17:00:00.000Z")),
            [
                need("hunger", 100_000, Some("You are very hungry.")),
                need("tiredness", 21_200, None),
                need(
                    "sweet-tooth",
                    100_000,
                    Some("You are craving something sweet.")
                ),
            ]
        );
    }

    #[test]
    fn she_falls_asleep_the_instant_her_tiredness_is_full_and_wakes_once_she_has_slept_a_full_rest()
    {
        let midnight = at("2026-12-07T00:00:00.000Z");
        let three_days = at("2026-12-10T00:00:00.000Z");
        let mut her = mira(&midnight);

        assert_eq!(
            her.clone().lived_until(&at("2026-12-07T18:52:04.528Z")),
            [],
            "a moment before, she is awake"
        );
        assert_eq!(
            her.lived_until(&three_days),
            [
                (at("2026-12-07T18:52:04.529Z"), Deed::FellAsleep),
                (at("2026-12-08T04:18:06.794Z"), Deed::WokeUp),
                (at("2026-12-08T23:10:11.323Z"), Deed::FellAsleep),
                (at("2026-12-09T08:36:13.588Z"), Deed::WokeUp),
            ]
        );
        assert_eq!(
            her.sleep,
            Some(Sleep {
                asleep: false,
                since: at("2026-12-09T08:36:13.588Z"),
            })
        );
    }

    #[test]
    fn asleep_she_wakes_a_full_rest_after_she_slept_whatever_her_needs_and_only_with_them_on_falls_asleep_by_herself()
     {
        let midnight = at("2026-12-07T00:00:00.000Z");
        let two = at("2026-12-07T02:00:00.000Z");
        let rested = at("2026-12-07T09:26:02.265Z");
        let three_days = at("2026-12-10T00:00:00.000Z");
        let mut without = Resident::new(Identifier::new("flat").unwrap(), &midnight);
        let mut on = mira(&midnight);
        let mut off = mira(&midnight);
        let mut off_asleep = mira(&midnight);
        let mut on_asleep = mira(&midnight);

        off.switched(false, &midnight).unwrap();
        on_asleep.switched(false, &midnight).unwrap();

        for her in [
            &mut without,
            &mut on,
            &mut off,
            &mut off_asleep,
            &mut on_asleep,
        ] {
            her.fell_asleep(&midnight);
        }

        off_asleep.switched(false, &two).unwrap();
        on_asleep.switched(true, &two).unwrap();

        let stood = felt(&off_asleep, &two);

        assert_eq!(
            without.clone().lived_until(&at("2026-12-06T23:00:00.000Z")),
            [],
            "a clock that went back is no time slept"
        );

        for (who, her) in [
            ("without needs", &mut without),
            ("with them on, hardly tired", &mut on),
            ("with them off", &mut off),
            ("with them switched off as she slept", &mut off_asleep),
            ("with them switched on as she slept", &mut on_asleep),
        ] {
            assert_eq!(
                her.clone().lived_until(&at("2026-12-07T09:26:02.264Z")),
                [],
                "{who}, a moment before"
            );
            assert_eq!(
                her.lived_until(&rested),
                [(rested.clone(), Deed::WokeUp)],
                "{who}"
            );
        }

        assert_eq!(
            felt(&off_asleep, &three_days),
            stood,
            "her needs stood still from the moment they were off, waking too"
        );

        for (who, her) in [("without needs", &mut without), ("with them off", &mut off)] {
            assert_eq!(
                her.lived_until(&three_days),
                [],
                "{who}, awake, she does not fall asleep by herself"
            );
        }

        let mut away = Resident::new(Identifier::new("flat").unwrap(), &midnight);

        away.fell_asleep(&midnight);
        away.moved_out(&two);
        away.returned(&at("2026-12-07T12:00:00.000Z"));
        assert_eq!(
            away.lived_until(&three_days),
            [(at("2026-12-07T19:26:02.265Z"), Deed::WokeUp)],
            "the ten hours she lived elsewhere are no time slept"
        );
    }
}
