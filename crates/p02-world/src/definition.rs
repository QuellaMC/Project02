//! What a world's package says of it: the world its living world is made
//! from, the plugins it comes with, and what is known about it.

use std::sync::Arc;

use p02_core::{Begins, SpeakerName};
use p02_shared::Identifier;
use serde_json::{Map, Value};

use crate::kind::Kind;
use crate::living::Place;
use crate::lore::Passage;
use crate::plugin::Plugin;

/// The most places a world's package gives, and the most things each of its
/// places holds.
const MOST_PLACES: usize = 32;
const MOST_THINGS: usize = 32;

/// A world as its package says it is: its id, which names its folders in
/// the home, its name, the date its first day is when it says one, its
/// places in order, the first where a character who comes to live there is
/// at first, its plugins, made, in order, and its lore, its passages in
/// order, shared by every copy of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldDefinition {
    id: Identifier,
    pub(crate) name: SpeakerName,
    pub(crate) begins: Option<Begins>,
    pub(crate) places: Vec<PlaceDefinition>,
    plugins: Vec<Arc<Plugin>>,
    lore: Arc<[Passage]>,
}

/// A place of a world's package: its id, its name, the icon and the tint it
/// is drawn with when the package names them, and the things in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PlaceDefinition {
    pub(crate) id: Identifier,
    pub(crate) name: SpeakerName,
    pub(crate) icon: Option<String>,
    pub(crate) tint: Option<String>,
    pub(crate) things: Vec<ThingDefinition>,
}

/// A thing in a place of a world's package: its name, the icon and the tint
/// it is drawn with when the package names them, and its kind when the
/// package names one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ThingDefinition {
    pub(crate) name: SpeakerName,
    pub(crate) icon: Option<String>,
    pub(crate) tint: Option<String>,
    pub(crate) kind: Option<Kind>,
}

/// The first rule a world's package breaks, in the order they are checked,
/// naming the member at fault.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum WorldDefinitionError {
    #[error("descriptor must be an object")]
    NotAnObject,
    #[error(
        "id must be an identifier in lowercase: a letter, then letters, numbers, dots, \
         underscores or hyphens, 128 at most"
    )]
    InvalidId,
    #[error("name must be one line of 1 to 128 characters with no blank space at either end")]
    InvalidName,
    #[error(
        "begins must be an object of a month from 1 to 12, a day that month has, and, when the \
         world counts years, a year from 100 to 9000"
    )]
    InvalidBegins,
    #[error("places must be an array of 1 to {MOST_PLACES} places")]
    InvalidPlaces,
    #[error("places[{0}] must be an object")]
    PlaceNotAnObject(usize),
    #[error("places[{0}].id must be an identifier in lowercase")]
    InvalidPlaceId(usize),
    #[error("places[{place}].id \"{id}\" is an earlier place's id too")]
    PlaceIdTaken { place: usize, id: Identifier },
    #[error(
        "places[{0}].name must be one line of 1 to 128 characters with no blank space at either \
         end"
    )]
    InvalidPlaceName(usize),
    #[error("places[{place}].{key} must be a name that is not blank")]
    InvalidPlaceLook { place: usize, key: &'static str },
    #[error("places[{0}].things must be an array of {MOST_THINGS} things at most")]
    InvalidThings(usize),
    #[error("places[{place}].things[{thing}] must be an object")]
    ThingNotAnObject { place: usize, thing: usize },
    #[error(
        "places[{place}].things[{thing}].name must be one line of 1 to 128 characters with no \
         blank space at either end"
    )]
    InvalidThingName { place: usize, thing: usize },
    #[error("places[{place}].things[{thing}].{key} must be a name that is not blank")]
    InvalidThingLook {
        place: usize,
        thing: usize,
        key: &'static str,
    },
    #[error("places[{place}].things[{thing}].kind must be the name of a kind of thing")]
    InvalidThingKind { place: usize, thing: usize },
}

impl WorldDefinitionError {
    /// The rule broken, in plain words, for a person who chose the file
    /// rather than wrote it.
    #[must_use]
    pub fn plainly(&self) -> &'static str {
        match self {
            Self::NotAnObject => {
                "This file gives the character's world in a way the app cannot read."
            }
            Self::InvalidId => {
                "This file does not give the character's world an id the app can use."
            }
            Self::InvalidName => "This file does not give the character's world a one-line name.",
            Self::InvalidBegins => {
                "This file gives the character's world a first day that is no date the app can \
                 use: a month, a day that month has, and a year from 100 to 9000 if it has one."
            }
            Self::InvalidPlaces => {
                "The character's world in this file does not have from 1 to 32 places."
            }
            Self::PlaceNotAnObject(_) => {
                "This file gives a place of the character's world in a way the app cannot read."
            }
            Self::InvalidPlaceId(_) => {
                "This file does not give a place of the character's world an id the app can use."
            }
            Self::PlaceIdTaken { .. } => {
                "This file gives two places of the character's world the same id."
            }
            Self::InvalidPlaceName(_) => {
                "This file does not give a place of the character's world a one-line name."
            }
            Self::InvalidPlaceLook { .. } => {
                "This file gives a place of the character's world a blank icon or tint."
            }
            Self::InvalidThings(_) => {
                "This file gives a place of the character's world more than 32 things, or lists \
                 them in a way the app cannot read."
            }
            Self::ThingNotAnObject { .. } => {
                "This file gives a thing in the character's world in a way the app cannot read."
            }
            Self::InvalidThingName { .. } => {
                "This file does not give a thing in the character's world a one-line name."
            }
            Self::InvalidThingLook { .. } => {
                "This file gives a thing in the character's world a blank icon or tint."
            }
            Self::InvalidThingKind { .. } => {
                "This file gives a thing in the character's world a kind the app does not know."
            }
        }
    }
}

impl WorldDefinition {
    /// Reads `value`, a world package's descriptor: its id, its name, the
    /// date it begins when it says one, and its places. What it holds that a
    /// world does not know is not read, and it says nothing of the world's
    /// plugins or its lore, the files beside it.
    ///
    /// # Errors
    ///
    /// [`WorldDefinitionError`] naming the first rule `value` breaks.
    pub fn from_value(value: &Value) -> Result<Self, WorldDefinitionError> {
        let world = value.as_object().ok_or(WorldDefinitionError::NotAnObject)?;
        let id = lowercase_id(world.get("id")).ok_or(WorldDefinitionError::InvalidId)?;
        let name = one_line(world.get("name")).ok_or(WorldDefinitionError::InvalidName)?;
        let begins = world
            .get("begins")
            .map(|begins| first_day(begins).ok_or(WorldDefinitionError::InvalidBegins))
            .transpose()?;
        let entries = world
            .get("places")
            .and_then(Value::as_array)
            .filter(|places| (1..=MOST_PLACES).contains(&places.len()))
            .ok_or(WorldDefinitionError::InvalidPlaces)?;
        let mut places: Vec<PlaceDefinition> = Vec::with_capacity(entries.len());

        for (index, entry) in entries.iter().enumerate() {
            let place = PlaceDefinition::read(index, entry, &places)?;

            places.push(place);
        }

        Ok(Self {
            id,
            name,
            begins,
            places,
            plugins: Vec::new(),
            lore: Arc::default(),
        })
    }

    /// The world with `plugins`, the files beside its descriptor, made, in
    /// their order.
    #[must_use]
    pub fn with_plugins(self, plugins: Vec<Arc<Plugin>>) -> Self {
        Self { plugins, ..self }
    }

    /// The world with `lore`, the passages beside its descriptor, in their
    /// order.
    #[must_use]
    pub fn with_lore(self, lore: Vec<Passage>) -> Self {
        Self {
            lore: lore.into(),
            ..self
        }
    }

    /// Its id, which names its folders in the home.
    #[must_use]
    pub fn id(&self) -> &Identifier {
        &self.id
    }

    #[must_use]
    pub fn name(&self) -> &SpeakerName {
        &self.name
    }

    /// Its places in order, as the living world made from it first has
    /// them: each drawn with the icon and the tint it names, or the plain
    /// ones.
    pub fn places(&self) -> impl Iterator<Item = Place> + '_ {
        self.places.iter().map(Place::of)
    }

    /// Whether it comes with a place of id `place`.
    #[must_use]
    pub fn has_place(&self, place: &Identifier) -> bool {
        self.places.iter().any(|held| held.id == *place)
    }

    /// Its plugins, made, in order.
    #[must_use]
    pub fn plugins(&self) -> &[Arc<Plugin>] {
        &self.plugins
    }

    /// Its lore, its passages in order.
    #[must_use]
    pub fn lore(&self) -> &[Passage] {
        &self.lore
    }
}

impl PlaceDefinition {
    /// The place `entry` gives, the world's place `index`, after `earlier`.
    fn read(index: usize, entry: &Value, earlier: &[Self]) -> Result<Self, WorldDefinitionError> {
        let place = entry
            .as_object()
            .ok_or(WorldDefinitionError::PlaceNotAnObject(index))?;
        let id =
            lowercase_id(place.get("id")).ok_or(WorldDefinitionError::InvalidPlaceId(index))?;

        if earlier.iter().any(|other| other.id == id) {
            return Err(WorldDefinitionError::PlaceIdTaken { place: index, id });
        }

        let name =
            one_line(place.get("name")).ok_or(WorldDefinitionError::InvalidPlaceName(index))?;
        let looked = |key| {
            look(place, key)
                .map_err(|key| WorldDefinitionError::InvalidPlaceLook { place: index, key })
        };
        let (icon, tint) = (looked("icon")?, looked("tint")?);
        let things = match place.get("things") {
            None => Vec::new(),
            Some(things) => things
                .as_array()
                .filter(|things| things.len() <= MOST_THINGS)
                .ok_or(WorldDefinitionError::InvalidThings(index))?
                .iter()
                .enumerate()
                .map(|(thing, entry)| ThingDefinition::read(index, thing, entry))
                .collect::<Result<_, _>>()?,
        };

        Ok(Self {
            id,
            name,
            icon,
            tint,
            things,
        })
    }
}

impl ThingDefinition {
    /// The thing `entry` gives, thing `thing` of place `place`.
    fn read(place: usize, thing: usize, entry: &Value) -> Result<Self, WorldDefinitionError> {
        let entry = entry
            .as_object()
            .ok_or(WorldDefinitionError::ThingNotAnObject { place, thing })?;
        let name = one_line(entry.get("name"))
            .ok_or(WorldDefinitionError::InvalidThingName { place, thing })?;
        let looked = |key| {
            look(entry, key).map_err(|key| WorldDefinitionError::InvalidThingLook {
                place,
                thing,
                key,
            })
        };
        let (icon, tint) = (looked("icon")?, looked("tint")?);
        let kind = entry
            .get("kind")
            .map(|kind| {
                kind.as_str()
                    .and_then(Kind::named)
                    .ok_or(WorldDefinitionError::InvalidThingKind { place, thing })
            })
            .transpose()?;

        Ok(Self {
            name,
            icon,
            tint,
            kind,
        })
    }
}

/// An identifier with no capital letter, since it names a folder or a file.
#[must_use]
pub fn lowercase_id(value: Option<&Value>) -> Option<Identifier> {
    value
        .and_then(Value::as_str)
        .filter(|text| !text.bytes().any(|byte| byte.is_ascii_uppercase()))
        .and_then(|text| Identifier::new(text).ok())
}

/// The date `begins` says a world's first day is: its `month`, its `day`
/// and, when the world counts years, its `year`; none for anything else.
fn first_day(begins: &Value) -> Option<Begins> {
    let begins = begins.as_object()?;
    let number = |key: &str| begins.get(key).and_then(Value::as_i64);
    let year = match begins.get("year") {
        None => None,
        Some(year) => Some(i16::try_from(year.as_i64()?).ok()?),
    };

    Begins::new(
        i8::try_from(number("month")?).ok()?,
        i8::try_from(number("day")?).ok()?,
        year,
    )
}

fn one_line(value: Option<&Value>) -> Option<SpeakerName> {
    value
        .and_then(Value::as_str)
        .and_then(|text| SpeakerName::new(text).ok())
}

/// The icon or the tint `key` names in `object`: none when it names none,
/// else a name that is not blank, judged no further, or the refusal naming
/// `key`.
pub(crate) fn look(
    object: &Map<String, Value>,
    key: &'static str,
) -> Result<Option<String>, &'static str> {
    object
        .get(key)
        .map(|value| {
            value
                .as_str()
                .filter(|name| !name.trim().is_empty())
                .map(str::to_owned)
                .ok_or(key)
        })
        .transpose()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn world() -> Value {
        json!({
            "id": "the-port",
            "name": "The Port",
            "begins": {"month": 3, "day": 21, "year": 212},
            "places": [
                {"id": "flat", "name": "The Flat", "icon": "bed", "tint": "indigo", "things": [
                    {"name": "Teapot", "icon": "cup", "tint": "brown", "kind": "drink"},
                    {"name": "Bike"},
                ]},
                {"id": "studio", "name": "The Studio"},
            ],
        })
    }

    fn with(pointer: &str, replacement: Value) -> Value {
        let mut value = world();

        *value.pointer_mut(pointer).unwrap() = replacement;
        value
    }

    #[test]
    fn a_world_reads_as_written_and_what_it_does_not_know_unread() {
        let mut written = world();

        written["$schema"] = json!(42);
        written["places"][1]["door"] = json!("blue");

        let read = WorldDefinition::from_value(&written).unwrap();
        let [flat, studio] = read.places.as_slice() else {
            panic!("two places");
        };

        assert_eq!(read.id().as_str(), "the-port");
        assert_eq!(read.name.as_str(), "The Port");
        assert_eq!(read.begins, Begins::new(3, 21, Some(212)));
        assert_eq!(
            (
                flat.id.as_str(),
                flat.name.as_str(),
                flat.icon.as_deref(),
                flat.tint.as_deref()
            ),
            ("flat", "The Flat", Some("bed"), Some("indigo"))
        );
        assert_eq!(
            flat.things
                .iter()
                .map(|thing| (
                    thing.name.as_str(),
                    thing.icon.as_deref(),
                    thing.tint.as_deref(),
                    thing.kind.map(Kind::name)
                ))
                .collect::<Vec<_>>(),
            [
                ("Teapot", Some("cup"), Some("brown"), Some("drink")),
                ("Bike", None, None, None)
            ]
        );
        assert_eq!(
            (
                studio.id.as_str(),
                studio.icon.as_ref(),
                studio.things.len()
            ),
            ("studio", None, 0)
        );

        for (begins, read) in [
            (json!({"month": 4, "day": 2}), Begins::new(4, 2, None)),
            (
                json!({"month": 2, "day": 29, "year": 2025}),
                Begins::new(2, 29, Some(2025)),
            ),
        ] {
            assert_eq!(
                WorldDefinition::from_value(&with("/begins", begins))
                    .unwrap()
                    .begins,
                read
            );
        }
    }

    #[test]
    fn a_world_is_refused_by_the_first_rule_it_breaks_naming_its_place() {
        let place = |index: usize| json!({"id": format!("place{index}"), "name": "A Place"});
        let thing = json!({"name": "A Thing"});
        let cases = [
            (json!(["the-port"]), "descriptor must be an object"),
            (
                with("/id", json!("The-Port")),
                "id must be an identifier in lowercase",
            ),
            (with("/id", json!("9port")), "id must be"),
            (with("/name", json!("The\nPort")), "name must be"),
            (with("/begins", json!("spring")), "begins must be an object"),
            (with("/begins/month", json!(13)), "begins must be"),
            (
                with("/begins", json!({"month": 2, "day": 30})),
                "begins must be",
            ),
            (with("/begins/day", json!(21.5)), "begins must be"),
            (with("/begins/year", json!(99)), "begins must be"),
            (with("/begins/year", json!(9001)), "begins must be"),
            (
                with("/places", json!([])),
                "places must be an array of 1 to 32",
            ),
            (
                with("/places", Value::Array((0..33).map(place).collect())),
                "places must be an array of 1 to 32",
            ),
            (
                with("/places/1", json!("studio")),
                "places[1] must be an object",
            ),
            (with("/places/1/id", json!("Studio")), "places[1].id"),
            (
                with("/places/1", json!({"id": "flat", "name": ""})),
                "places[1].id \"flat\" is an earlier place's id too",
            ),
            (with("/places/1/name", json!("  ")), "places[1].name"),
            (
                with("/places/0/icon", json!(" ")),
                "places[0].icon must be a name that is not blank",
            ),
            (with("/places/0/tint", json!(7)), "places[0].tint"),
            (
                with("/places/0/things", Value::Array(vec![thing; 33])),
                "places[0].things must be an array of 32 things at most",
            ),
            (with("/places/0/things", json!({})), "places[0].things"),
            (
                with("/places/0/things/1", json!("Bike")),
                "places[0].things[1] must be an object",
            ),
            (
                with("/places/0/things/1/name", json!("")),
                "places[0].things[1].name",
            ),
            (
                with("/places/0/things/0/tint", json!("")),
                "places[0].things[0].tint must be a name that is not blank",
            ),
            (
                with("/places/0/things/0/kind", json!("vase")),
                "places[0].things[0].kind must be the name of a kind of thing",
            ),
        ];

        for (value, fragment) in cases {
            let refusal = WorldDefinition::from_value(&value).unwrap_err();

            assert!(
                refusal.to_string().contains(fragment),
                "{refusal} lacks {fragment}"
            );
        }
    }
}
