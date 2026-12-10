use std::collections::BTreeMap;
use std::fmt;

use p02_core::{CharacterProfile, LanguageTag, SleepTimes, SpeakerName, time_of_day};
use p02_shared::Identifier;
use p02_world::{NeedsDefinition, NeedsDefinitionError, WORLD_PLUGIN, lowercase_id};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

const FORMAT: &str = "project02.character.v1";

/// The most a descriptor may weigh.
pub(crate) const MAX_DESCRIPTOR_BYTES: usize = 64 * 1024;

/// A character as her package defines her: who she is, one line about her
/// when it gives one, the language she speaks when it names one, the
/// persona the model is given, the version of that content, the plugins
/// she expects, her translation notes, the world she lives in when it
/// names one, her needs when it says she has any, when she sleeps when it
/// says, and the file of her portrait when it holds one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CharacterDefinition {
    pub profile: CharacterProfile,
    /// What a person adding her from a file reads of her before she is
    /// added; nothing else reads it.
    pub about: Option<String>,
    /// The language she speaks, as her package writes its tag, when her
    /// story fixes one: it becomes her own setting, where the person can
    /// change it.
    pub language: Option<LanguageTag>,
    pub persona: Persona,
    pub version: CharacterVersion,
    /// Whether she starts switched off: her own switch is then off until
    /// the person switches her on.
    pub starts_off: bool,
    pub plugins: PluginExpectations,
    pub translation: TranslationNotes,
    /// The id of the world she lives in: a world package of that id is what
    /// the home makes its living world from, the first time it is read.
    pub world: Option<Identifier>,
    /// What her package says of her needs: only a package that names a
    /// world says she has any.
    pub needs: Option<NeedsDefinition>,
    /// When she winds down and when she gets up: her phone's Clock takes
    /// them as its own once, and from then on they are hers.
    pub sleep: Option<SleepTimes>,
    /// The file of her folder that holds her portrait, the first of its
    /// names the folder holds: only its name is known here, and the
    /// picture is read when it is asked for.
    pub portrait: Option<&'static str>,
}

/// A character's persona: one section or more, in order, none blank, those
/// her descriptor gives and then those of her description's files.
/// Persona only: the runtime's own instructions are not a package's to
/// change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Persona(Vec<String>);

impl Persona {
    #[must_use]
    pub fn sections(&self) -> &[String] {
        &self.0
    }
}

/// The version of a character's content, three numbers of 1 to 9 digits
/// such as `1.0.0` as her package states it. It is recorded in her data,
/// read back as it was recorded, and compared as written: any other version
/// is an upgrade.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CharacterVersion(String);

/// Why a text is not a [`CharacterVersion`].
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("not a character version: three numbers of 1 to 9 digits joined by '.', such as 1.0.0")]
pub struct ParseCharacterVersionError;

impl CharacterVersion {
    /// # Errors
    ///
    /// [`ParseCharacterVersionError`] when `value` is not three numbers of
    /// 1 to 9 ASCII digits joined by `.`.
    pub fn new(value: &str) -> Result<Self, ParseCharacterVersionError> {
        let parts: Vec<&str> = value.split('.').collect();
        let valid = parts.len() == 3
            && parts.iter().all(|part| {
                (1..=9).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_digit())
            });

        if valid {
            Ok(Self(value.to_owned()))
        } else {
            Err(ParseCharacterVersionError)
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for CharacterVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// The plugins a character's package lists: required ones and recommended
/// ones, and values for their settings, by plugin. Shape only: whether they
/// are installed, and whether the values fit, is judged against the
/// installed plugins when she starts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PluginExpectations {
    required: Vec<Identifier>,
    recommended: Vec<Identifier>,
    config: BTreeMap<Identifier, Map<String, Value>>,
}

impl PluginExpectations {
    /// Each plugin's values, keyed as the package wrote them.
    #[must_use]
    pub fn config(&self) -> &BTreeMap<Identifier, Map<String, Value>> {
        &self.config
    }
}

/// Her translation notes as her package gives them, each when it does: how
/// some of her words are put for the person, and how she sounds. Shape
/// only: her settings judge them when they become hers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TranslationNotes {
    words: Option<Value>,
    tone: Option<Value>,
}

impl TranslationNotes {
    #[must_use]
    pub fn words(&self) -> Option<&Value> {
        self.words.as_ref()
    }

    #[must_use]
    pub fn tone(&self) -> Option<&Value> {
        self.tone.as_ref()
    }
}

/// The first rule a descriptor breaks, in the order they are checked.
#[derive(Debug, thiserror::Error)]
pub enum ParseDescriptorError {
    #[error("character package descriptor exceeds the size limit of 64 KiB")]
    TooLarge,
    #[error("character package descriptor must contain valid JSON")]
    NotJson(#[source] serde_json::Error),
    #[error("character package {0} must be an object")]
    NotAnObject(&'static str),
    #[error("character package format must be \"{FORMAT}\"")]
    UnsupportedFormat,
    #[error(
        "character package identity.id must start with a letter and use only letters, numbers, \
         dots, underscores or hyphens, 128 at most"
    )]
    InvalidId,
    #[error(
        "character package identity.displayName must be one line of 1 to 128 characters with no \
         blank space at either end"
    )]
    InvalidDisplayName,
    #[error(
        "character package identity.about must be one line of 1 to 128 characters with no blank \
         space at either end"
    )]
    InvalidAbout,
    #[error(
        "character package identity.language must be a language tag such as \"ja\" or \"pt-BR\""
    )]
    InvalidLanguage,
    #[error("character package persona.system must be an array of one section or more")]
    NoPersona,
    #[error("character package persona.system[{0}] must be a non-blank string")]
    InvalidSection(usize),
    #[error("character package meta.version must be a version such as \"1.0.0\"")]
    InvalidVersion,
    #[error("character package meta.startsOff must be true or false")]
    InvalidStartsOff,
    #[error("character package plugins.{0} must be an array of plugin ids")]
    InvalidPluginList(&'static str),
    #[error("character package plugins.config must be an object keyed by plugin id")]
    ConfigNotAnObject,
    #[error("character package plugins.config key \"{0}\" is not a plugin id")]
    InvalidConfigKey(String),
    #[error("character package plugins.config[\"{0}\"] must be an object")]
    ConfigEntryNotAnObject(Identifier),
    #[error("character package world must be the id of a world, an identifier in lowercase")]
    InvalidWorld,
    #[error("character package needs must come with a world")]
    NeedsWithoutWorld,
    #[error("character package {0}")]
    Needs(NeedsDefinitionError),
    #[error(
        "character package sleep.{0} must be a time of day on a 24-hour clock, written HH:MM, \
         such as \"07:00\""
    )]
    InvalidSleepTime(&'static str),
    #[error("character package must give her description, in persona.system or in description/")]
    NoDescription,
}

impl ParseDescriptorError {
    /// The rule broken, in plain words, for a person who chose the file
    /// rather than wrote it.
    #[must_use]
    pub fn plainly(&self) -> &'static str {
        match self {
            Self::TooLarge => "This file is too large to be a character file.",
            Self::NotJson(_) | Self::NotAnObject("descriptor") | Self::UnsupportedFormat => {
                "This file is not a character file this app can read."
            }
            Self::NotAnObject("identity") | Self::InvalidId => {
                "This file does not give the character an id the app can use."
            }
            Self::InvalidDisplayName => "This file does not give the character a one-line name.",
            Self::InvalidAbout => {
                "The line about the character in this file is not one line of at most 128 \
                 characters."
            }
            Self::InvalidLanguage => {
                "Her language is not a language tag such as \"ja\" or \"pt-BR\"."
            }
            Self::NotAnObject("persona")
            | Self::NoPersona
            | Self::InvalidSection(_)
            | Self::NoDescription => "This file does not say who the character is.",
            Self::NotAnObject("meta") | Self::InvalidVersion => {
                "This file does not give its version as three numbers, such as 1.0.0."
            }
            Self::InvalidStartsOff => {
                "This file says whether the character starts switched off in a way the app cannot \
                 read."
            }
            Self::NotAnObject("translation") => {
                "This file gives the character's translation notes in a way the app cannot read."
            }
            Self::NotAnObject("sleep") | Self::InvalidSleepTime(_) => {
                "This file gives the character's sleep times in a way the app cannot read."
            }
            Self::NotAnObject(_)
            | Self::InvalidPluginList(_)
            | Self::ConfigNotAnObject
            | Self::InvalidConfigKey(_)
            | Self::ConfigEntryNotAnObject(_) => {
                "This file lists the character's features in a way the app cannot read."
            }
            Self::InvalidWorld => {
                "This file gives the character's world in a way the app cannot read."
            }
            Self::NeedsWithoutWorld => {
                "This file says the character has needs, but gives her no world to have them in."
            }
            Self::Needs(refusal) => refusal.plainly(),
        }
    }
}

impl CharacterDefinition {
    /// What her descriptor `bytes`, UTF-8 JSON of at most 64 KiB, says of
    /// her, which her package's other files go on from: her persona has the
    /// sections it gives, none when it has no persona, and she has no
    /// portrait. What it holds that a descriptor does not know is not read.
    pub(crate) fn read_descriptor(bytes: &[u8]) -> Result<Self, ParseDescriptorError> {
        if bytes.len() > MAX_DESCRIPTOR_BYTES {
            return Err(ParseDescriptorError::TooLarge);
        }

        let value: Value = serde_json::from_slice(bytes).map_err(ParseDescriptorError::NotJson)?;
        let descriptor = object(Some(&value), "descriptor")?;

        if text(descriptor, "format") != Some(FORMAT) {
            return Err(ParseDescriptorError::UnsupportedFormat);
        }

        let profile = profile(descriptor)?;
        let about = about(descriptor)?;
        let language = language(descriptor)?;
        let persona = persona(descriptor)?;
        let version = version(descriptor)?;
        let starts_off = starts_off(descriptor)?;
        let plugins = plugins(descriptor)?;
        let translation = translation(descriptor)?;
        let world = world(descriptor)?;
        let needs = needs(descriptor, world.as_ref())?;
        let sleep = sleep(descriptor)?;

        Ok(Self {
            profile,
            about,
            language,
            persona: Persona(persona),
            version,
            starts_off,
            plugins,
            translation,
            world,
            needs,
            sleep,
            portrait: None,
        })
    }

    /// Her description going on with `sections` after her persona's own.
    pub(crate) fn with_description(
        mut self,
        sections: Vec<String>,
    ) -> Result<Self, ParseDescriptorError> {
        self.persona.0.extend(sections);

        if self.persona.0.is_empty() {
            return Err(ParseDescriptorError::NoDescription);
        }

        Ok(self)
    }

    /// The plugins her package switches on, each once: those it requires,
    /// then those it recommends, which do alike, and the world's exactly
    /// when it names a world, since she lives in it through that plugin.
    #[must_use]
    #[expect(
        clippy::missing_panics_doc,
        reason = "the world's plugin is named by an identifier"
    )]
    pub fn expected_plugins(&self) -> Vec<Identifier> {
        let mut expected: Vec<Identifier> = Vec::new();

        for id in self
            .plugins
            .required
            .iter()
            .chain(&self.plugins.recommended)
        {
            if id.as_str() != WORLD_PLUGIN && !expected.contains(id) {
                expected.push(id.clone());
            }
        }

        if self.world.is_some() {
            expected.push(
                Identifier::new(WORLD_PLUGIN)
                    .expect("the world's plugin is named by an identifier"),
            );
        }

        expected
    }
}

fn profile(descriptor: &Map<String, Value>) -> Result<CharacterProfile, ParseDescriptorError> {
    let identity = object(descriptor.get("identity"), "identity")?;

    Ok(CharacterProfile {
        id: text(identity, "id")
            .and_then(|id| Identifier::new(id).ok())
            .ok_or(ParseDescriptorError::InvalidId)?,
        display_name: text(identity, "displayName")
            .and_then(|name| SpeakerName::new(name).ok())
            .ok_or(ParseDescriptorError::InvalidDisplayName)?,
    })
}

/// One line about her, held to the bound of her name.
fn about(descriptor: &Map<String, Value>) -> Result<Option<String>, ParseDescriptorError> {
    object(descriptor.get("identity"), "identity")?
        .get("about")
        .map(|about| {
            about
                .as_str()
                .filter(|about| SpeakerName::new(about).is_ok())
                .map(str::to_owned)
                .ok_or(ParseDescriptorError::InvalidAbout)
        })
        .transpose()
}

/// The language she speaks, when her package names one.
fn language(descriptor: &Map<String, Value>) -> Result<Option<LanguageTag>, ParseDescriptorError> {
    object(descriptor.get("identity"), "identity")?
        .get("language")
        .map(|language| {
            language
                .as_str()
                .and_then(|language| LanguageTag::parse(language).ok())
                .ok_or(ParseDescriptorError::InvalidLanguage)
        })
        .transpose()
}

/// The sections of her persona, none when her descriptor has none: her
/// description's files may say who she is.
fn persona(descriptor: &Map<String, Value>) -> Result<Vec<String>, ParseDescriptorError> {
    if descriptor.get("persona").is_none() {
        return Ok(Vec::new());
    }

    let persona = object(descriptor.get("persona"), "persona")?;
    let sections = match persona.get("system") {
        Some(Value::Array(sections)) if !sections.is_empty() => sections,
        _ => return Err(ParseDescriptorError::NoPersona),
    };

    sections
        .iter()
        .enumerate()
        .map(|(index, section)| {
            section
                .as_str()
                .filter(|text| !text.trim().is_empty())
                .map(str::to_owned)
                .ok_or(ParseDescriptorError::InvalidSection(index))
        })
        .collect()
}

fn version(descriptor: &Map<String, Value>) -> Result<CharacterVersion, ParseDescriptorError> {
    text(object(descriptor.get("meta"), "meta")?, "version")
        .and_then(|version| CharacterVersion::new(version).ok())
        .ok_or(ParseDescriptorError::InvalidVersion)
}

/// Whether she starts switched off, which she does not when her package
/// does not say.
fn starts_off(descriptor: &Map<String, Value>) -> Result<bool, ParseDescriptorError> {
    match object(descriptor.get("meta"), "meta")?.get("startsOff") {
        None => Ok(false),
        Some(Value::Bool(starts_off)) => Ok(*starts_off),
        Some(_) => Err(ParseDescriptorError::InvalidStartsOff),
    }
}

fn plugins(descriptor: &Map<String, Value>) -> Result<PluginExpectations, ParseDescriptorError> {
    if descriptor.get("plugins").is_none() {
        return Ok(PluginExpectations::default());
    }

    let plugins = object(descriptor.get("plugins"), "plugins")?;

    Ok(PluginExpectations {
        required: plugin_ids(plugins.get("required"), "required")?,
        recommended: plugin_ids(plugins.get("recommended"), "recommended")?,
        config: plugin_config(plugins.get("config"))?,
    })
}

/// The ids of list `list`, each once, in the order the package lists them.
fn plugin_ids(
    value: Option<&Value>,
    list: &'static str,
) -> Result<Vec<Identifier>, ParseDescriptorError> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    let entries = value
        .as_array()
        .ok_or(ParseDescriptorError::InvalidPluginList(list))?;
    let mut ids: Vec<Identifier> = Vec::with_capacity(entries.len());

    for entry in entries {
        let id = entry
            .as_str()
            .and_then(|id| Identifier::new(id).ok())
            .ok_or(ParseDescriptorError::InvalidPluginList(list))?;

        if !ids.contains(&id) {
            ids.push(id);
        }
    }

    Ok(ids)
}

fn plugin_config(
    value: Option<&Value>,
) -> Result<BTreeMap<Identifier, Map<String, Value>>, ParseDescriptorError> {
    let Some(value) = value else {
        return Ok(BTreeMap::new());
    };

    value
        .as_object()
        .ok_or(ParseDescriptorError::ConfigNotAnObject)?
        .iter()
        .map(|(key, values)| {
            let plugin = Identifier::new(key)
                .map_err(|_| ParseDescriptorError::InvalidConfigKey(key.clone()))?;

            match values {
                Value::Object(values) => Ok((plugin, values.clone())),
                _ => Err(ParseDescriptorError::ConfigEntryNotAnObject(plugin)),
            }
        })
        .collect()
}

/// Her translation notes, read as a plugin's values are: each kept as
/// written.
fn translation(descriptor: &Map<String, Value>) -> Result<TranslationNotes, ParseDescriptorError> {
    if descriptor.get("translation").is_none() {
        return Ok(TranslationNotes::default());
    }

    let notes = object(descriptor.get("translation"), "translation")?;

    Ok(TranslationNotes {
        words: notes.get("words").cloned(),
        tone: notes.get("tone").cloned(),
    })
}

/// The id of the world she lives in, when her package names one: the id
/// itself, or the `id` of the world a package once held whole in her
/// descriptor, which is all of it read now.
fn world(descriptor: &Map<String, Value>) -> Result<Option<Identifier>, ParseDescriptorError> {
    descriptor
        .get("world")
        .map(|world| {
            lowercase_id(Some(world))
                .or_else(|| lowercase_id(world.get("id")))
                .ok_or(ParseDescriptorError::InvalidWorld)
        })
        .transpose()
}

/// Her needs, when her package says she has any, read by their own rules:
/// a package that names no `world` says nothing of them.
fn needs(
    descriptor: &Map<String, Value>,
    world: Option<&Identifier>,
) -> Result<Option<NeedsDefinition>, ParseDescriptorError> {
    let Some(needs) = descriptor.get("needs") else {
        return Ok(None);
    };

    if world.is_none() {
        return Err(ParseDescriptorError::NeedsWithoutWorld);
    }

    NeedsDefinition::from_value(needs)
        .map(Some)
        .map_err(ParseDescriptorError::Needs)
}

/// When she sleeps, when her package says: both times, each as a package
/// writes a time of day, whether or not it names a world.
fn sleep(descriptor: &Map<String, Value>) -> Result<Option<SleepTimes>, ParseDescriptorError> {
    if descriptor.get("sleep").is_none() {
        return Ok(None);
    }

    let sleep = object(descriptor.get("sleep"), "sleep")?;
    let time = |member: &'static str| {
        text(sleep, member)
            .and_then(time_of_day)
            .ok_or(ParseDescriptorError::InvalidSleepTime(member))
    };

    Ok(Some(SleepTimes {
        wind_down: time("windDown")?,
        wake_up: time("wakeUp")?,
    }))
}

/// The object `value` holds, or the refusal naming `part`.
fn object<'a>(
    value: Option<&'a Value>,
    part: &'static str,
) -> Result<&'a Map<String, Value>, ParseDescriptorError> {
    value
        .and_then(Value::as_object)
        .ok_or(ParseDescriptorError::NotAnObject(part))
}

fn text<'a>(object: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    object.get(key).and_then(Value::as_str)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn descriptor() -> Value {
        json!({
            "format": "project02.character.v1",
            "identity": {"id": "nova", "displayName": "Nova"},
            "persona": {"system": ["You are Nova."]},
            "meta": {"version": "1.0.0"},
            "plugins": {
                "required": ["character-state"],
                "recommended": ["reply-style"],
                "config": {"reply-style": {"tone": "warm"}},
            },
        })
    }

    fn with(changes: &[(&str, Value)]) -> Vec<u8> {
        let mut value = descriptor();

        for (pointer, replacement) in changes {
            match pointer.rsplit_once('/') {
                Some((parent, key)) => {
                    value
                        .pointer_mut(parent)
                        .and_then(Value::as_object_mut)
                        .unwrap()
                        .insert(key.to_owned(), replacement.clone());
                }
                None => value = replacement.clone(),
            }
        }

        value.to_string().into_bytes()
    }

    fn without(field: &str) -> Vec<u8> {
        let mut value = descriptor();

        value.as_object_mut().unwrap().remove(field);
        value.to_string().into_bytes()
    }

    #[test]
    fn a_descriptor_reads_as_written_each_plugin_once_and_what_it_does_not_know_unread() {
        let emoji = "\u{1f600}";
        let bytes = with(&[
            ("/$schema", json!(42)),
            ("/identity/pronouns", json!("she/her")),
            ("/identity/displayName", json!(emoji.repeat(128))),
            ("/identity/about", json!("A quiet one, who notices things.")),
            ("/identity/language", json!("pt-BR")),
            ("/persona/system", json!(["First.", "Second."])),
            ("/meta/version", json!("999999999.0.01")),
            ("/meta/startsOff", json!(true)),
            (
                "/plugins/required",
                json!(["character-state", "mem0", "character-state", "world"]),
            ),
            (
                "/plugins/config",
                json!({"zeta-plugin": {"b": 1, "a": [true]}, "alpha-plugin": {"z": null, "y": 2}}),
            ),
            (
                "/translation",
                json!({"words": [{"hers": "ダーリン"}], "tone": 42, "voice": "low"}),
            ),
            ("/world", json!("the-port")),
            ("/needs", json!({"ratios": {"hunger": 1.5}})),
        ]);
        let definition = CharacterDefinition::read_descriptor(&bytes).unwrap();
        let config = definition.plugins.config();
        let ids = |plugins: Vec<Identifier>| {
            plugins
                .iter()
                .map(|plugin| plugin.as_str().to_owned())
                .collect::<Vec<_>>()
        };

        assert_eq!(definition.profile.id.as_str(), "nova");
        assert_eq!(definition.profile.display_name.as_str(), emoji.repeat(128));
        assert_eq!(
            definition.about.as_deref(),
            Some("A quiet one, who notices things.")
        );
        assert_eq!(
            definition.language.as_ref().map(LanguageTag::as_str),
            Some("pt-BR")
        );
        assert_eq!(definition.persona.sections(), ["First.", "Second."]);
        assert_eq!(definition.version.as_str(), "999999999.0.01");
        assert!(definition.starts_off);
        assert_eq!(
            ids(definition.expected_plugins()),
            ["character-state", "mem0", "reply-style", "world"]
        );
        assert_eq!(
            definition.world.as_ref().map(Identifier::as_str),
            Some("the-port")
        );
        assert_eq!(
            definition.needs,
            NeedsDefinition::from_value(&json!({"ratios": {"hunger": 1.5}})).ok()
        );
        assert_eq!(
            config.keys().map(Identifier::as_str).collect::<Vec<_>>(),
            ["alpha-plugin", "zeta-plugin"]
        );
        assert_eq!(
            config
                .values()
                .map(|values| values.keys().map(String::as_str).collect::<Vec<_>>())
                .collect::<Vec<_>>(),
            [["z", "y"], ["b", "a"]]
        );
        assert_eq!(
            (
                definition.translation.words(),
                definition.translation.tone()
            ),
            (Some(&json!([{"hers": "ダーリン"}])), Some(&json!(42)))
        );
        assert_eq!(
            CharacterDefinition::read_descriptor(&without("plugins"))
                .unwrap()
                .plugins,
            PluginExpectations::default()
        );
        let plain = CharacterDefinition::read_descriptor(&with(&[(
            "/plugins/recommended",
            json!(["world", "reply-style", "character-state"]),
        )]))
        .unwrap();

        assert_eq!(plain.about, None);
        assert_eq!(plain.language, None);
        assert!(!plain.starts_off);
        assert_eq!(plain.translation, TranslationNotes::default());
        assert_eq!(plain.world, None);
        assert_eq!(plain.needs, None);
        assert_eq!(
            ids(plain.expected_plugins()),
            ["character-state", "reply-style"]
        );
    }

    #[test]
    fn a_descriptor_is_refused_by_the_first_rule_it_breaks_naming_its_place() {
        let mut invalid_utf8 = with(&[("/identity/displayName", json!("Nova__"))]);
        let at = invalid_utf8
            .windows(2)
            .position(|pair| pair == b"__")
            .unwrap();

        invalid_utf8[at] = 0xff;

        let cases: Vec<(Vec<u8>, &str)> = vec![
            (
                with(&[("/format", json!("x".repeat(MAX_DESCRIPTOR_BYTES)))]),
                "size limit",
            ),
            (b"{not json".to_vec(), "valid JSON"),
            (invalid_utf8, "valid JSON"),
            (with(&[("", json!([]))]), "descriptor must be an object"),
            (
                with(&[("/format", json!("project02.character.v2"))]),
                "format must be \"project02.character.v1\"",
            ),
            (without("identity"), "identity must be an object"),
            (with(&[("/identity/id", json!("9nova"))]), "identity.id"),
            (
                with(&[("/identity/displayName", json!("   "))]),
                "identity.displayName",
            ),
            (
                with(&[("/identity/displayName", json!("Nova\nError: failed"))]),
                "identity.displayName",
            ),
            (
                with(&[("/identity/about", json!("Quiet.\nAnd more."))]),
                "identity.about",
            ),
            (
                with(&[
                    ("/identity/language", json!("ja_JP")),
                    ("/persona/system", json!([])),
                ]),
                "identity.language",
            ),
            (
                with(&[("/persona/system", json!([]))]),
                "persona.system must be an array of one section or more",
            ),
            (
                with(&[("/persona/system", json!(["You are Nova.", "  "]))]),
                "persona.system[1]",
            ),
            (with(&[("/meta", json!("1.0.0"))]), "meta must be an object"),
            (with(&[("/meta/version", json!("v1"))]), "meta.version"),
            (with(&[("/meta/startsOff", json!("yes"))]), "meta.startsOff"),
            (
                with(&[("/plugins", json!(["reply-style"]))]),
                "plugins must be an object",
            ),
            (
                with(&[("/plugins/recommended", json!(["9starts"]))]),
                "plugins.recommended must be an array of plugin ids",
            ),
            (
                with(&[("/plugins/config", json!(["reply-style"]))]),
                "plugins.config must be an object",
            ),
            (
                with(&[("/plugins/config", json!({"9x": {}}))]),
                "plugins.config key \"9x\"",
            ),
            (
                with(&[("/plugins/config", json!({"alpha": "warm"}))]),
                "plugins.config[\"alpha\"] must be an object",
            ),
            (
                with(&[("/translation", json!(["ダーリン", "Darling"]))]),
                "translation must be an object",
            ),
            (
                with(&[("/world", json!("The-Port"))]),
                "character package world must be the id of a world",
            ),
        ];

        for (bytes, fragment) in cases {
            let refusal = CharacterDefinition::read_descriptor(&bytes).unwrap_err();

            assert!(
                refusal.to_string().contains(fragment),
                "{refusal} lacks {fragment}"
            );
        }

        assert_eq!(
            CharacterDefinition::read_descriptor(&with(&[("/world", json!("The Port"))]))
                .unwrap_err()
                .plainly(),
            "This file gives the character's world in a way the app cannot read."
        );
    }

    #[test]
    fn her_needs_are_refused_without_a_world_and_by_the_first_rule_they_break_naming_the_member() {
        let sweet_tooth = json!({
            "id": "sweet-tooth",
            "name": "Sweet Tooth",
            "grows": "Craves Sweets",
            "icon": "heart",
            "hours": 12,
            "feels": ["You would like some.", "You want some.", "You are craving some."],
            "easedBy": ["cake", "chocolate"],
        });
        // Her package with a world, and `replacement` at `pointer` among
        // her needs.
        let needs = |pointer: &str, replacement: Value| {
            let mut value = descriptor();

            value["world"] = json!("the-port");
            value["needs"] = json!({"ratios": {"hunger": 1.5}, "own": [sweet_tooth]});
            *value.pointer_mut(pointer).unwrap() = replacement;
            value.to_string().into_bytes()
        };
        let cases = [
            (
                with(&[("/needs", json!({}))]),
                "character package needs must come with a world",
            ),
            (
                needs("/needs", json!([])),
                "character package needs must be an object",
            ),
            (
                needs("/needs/own", Value::Array(vec![sweet_tooth.clone(); 9])),
                "needs.own must be an array of 8 needs at most",
            ),
            (
                needs("/needs/own/0", json!("sweet-tooth")),
                "needs.own[0] must be an object",
            ),
            (
                needs("/needs/own/0/id", json!("9sweet")),
                "needs.own[0].id must be an identifier",
            ),
            (
                needs("/needs/own/0/id", json!("hunger")),
                "needs.own[0].id \"hunger\" is the id of a need she has already",
            ),
            (
                needs("/needs/own", json!([sweet_tooth, sweet_tooth])),
                "needs.own[1].id \"sweet-tooth\" is the id of a need she has already",
            ),
            (
                needs("/needs/own/0/name", json!("Sweet\nTooth")),
                "needs.own[0].name must be one line of 1 to 40 characters",
            ),
            (
                needs("/needs/own/0/grows", json!("c".repeat(41))),
                "needs.own[0].grows must be one line of 1 to 40 characters",
            ),
            (
                needs("/needs/own/0/icon", json!(" ")),
                "needs.own[0].icon must be a name that is not blank",
            ),
            (
                needs("/needs/own/0/hours", json!(721)),
                "needs.own[0].hours must be a whole number from 1 to 720",
            ),
            (
                needs("/needs/own/0/feels", json!(["Sweet.", "Sweeter."])),
                "needs.own[0].feels must be three sentences",
            ),
            (
                needs("/needs/own/0/easedBy", json!([])),
                "needs.own[0].easedBy must be an array of 1 to 16 words",
            ),
            (
                needs("/needs/ratios", json!([1.5])),
                "needs.ratios must be an object keyed by need id",
            ),
            (
                needs("/needs/ratios", json!({"thirst": 1})),
                "needs.ratios key \"thirst\" names no need she has",
            ),
            (
                needs("/needs/ratios", json!({"sweet-tooth": 4.5})),
                "needs.ratios[\"sweet-tooth\"] must be a number from 0.25 to 4",
            ),
        ];

        for (bytes, fragment) in cases {
            let refusal = CharacterDefinition::read_descriptor(&bytes).unwrap_err();

            assert!(
                refusal.to_string().contains(fragment),
                "{refusal} lacks {fragment}"
            );
        }

        assert_eq!(
            CharacterDefinition::read_descriptor(&with(&[("/needs", json!({}))]))
                .unwrap_err()
                .plainly(),
            "This file says the character has needs, but gives her no world to have them in."
        );
    }

    #[test]
    fn her_sleep_times_are_read_with_or_without_a_world_and_refused_naming_the_member() {
        let times = |bytes: &[u8]| {
            CharacterDefinition::read_descriptor(bytes)
                .unwrap()
                .sleep
                .map(|sleep| (sleep.wind_down.to_string(), sleep.wake_up.to_string()))
        };
        let sleep = |given: Value| with(&[("/sleep", given)]);
        let mut in_a_world = descriptor();

        in_a_world["world"] = json!("the-port");
        in_a_world["sleep"] = json!({"windDown": "00:05", "wakeUp": "09:45"});

        assert_eq!(
            times(&sleep(
                json!({"windDown": "23:30", "wakeUp": "07:00", "nap": "14:00"})
            )),
            Some(("23:30:00".to_owned(), "07:00:00".to_owned()))
        );
        assert_eq!(
            times(in_a_world.to_string().as_bytes()),
            Some(("00:05:00".to_owned(), "09:45:00".to_owned()))
        );
        assert_eq!(times(descriptor().to_string().as_bytes()), None);

        for (given, fragment) in [
            (json!("23:30"), "character package sleep must be an object"),
            (
                json!({"wakeUp": "07:00"}),
                "character package sleep.windDown must be a time of day on a 24-hour clock, \
                 written HH:MM, such as \"07:00\"",
            ),
            (
                json!({"windDown": "24:00", "wakeUp": "07:00"}),
                "sleep.windDown",
            ),
            (
                json!({"windDown": "23:60", "wakeUp": "07:00"}),
                "sleep.windDown",
            ),
            (json!({"windDown": "23:30"}), "sleep.wakeUp"),
            (
                json!({"windDown": "23:30", "wakeUp": "7:00"}),
                "sleep.wakeUp",
            ),
            (
                json!({"windDown": "23:30", "wakeUp": "07:00:00"}),
                "sleep.wakeUp",
            ),
            (json!({"windDown": "23:30", "wakeUp": 700}), "sleep.wakeUp"),
        ] {
            let refusal = CharacterDefinition::read_descriptor(&sleep(given)).unwrap_err();

            assert!(
                refusal.to_string().contains(fragment),
                "{refusal} lacks {fragment}"
            );
            assert_eq!(
                refusal.plainly(),
                "This file gives the character's sleep times in a way the app cannot read."
            );
        }
    }

    #[test]
    fn a_character_version_is_accepted_only_in_its_spelling() {
        for (text, accepted) in [
            ("1.0.0", true),
            ("01.20.300", true),
            ("123456789.0.0", true),
            ("1.0", false),
            ("1.0.0.0", false),
            ("1.0.x", false),
            ("1..0", false),
            ("1.0.1234567890", false),
            ("v1.0.0", false),
        ] {
            assert_eq!(CharacterVersion::new(text).is_ok(), accepted, "{text}");
        }
    }
}
