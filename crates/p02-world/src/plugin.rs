//! A world's plugin: its one file, a script that exports its manifest
//! beside any of the functions a world calls, made once for each text and
//! kept, so a broken one is refused with its world's package; and what it
//! tells her, by a call that only reads, its one global `world` holding the
//! time.

use std::cell::{RefCell, RefMut};
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use p02_box::{Itself, MemberError, Now, is_one_line};
use p02_contracts::TEXT_FILE_KIB;
use p02_shared::Identifier;
use rquickjs::{Ctx, Object};
use serde::Deserialize;
use serde_json::{Map, Value, json};

/// The format of a world plugin's manifest.
const FORMAT: &str = "project02.world-plugin.v1";

/// The functions a world calls, the only ones a plugin exports.
const FUNCTIONS: [&str; 4] = ["began", "rang", "tells", "used"];

const TELLS: &str = "tells";

/// What a plugin's `tells` answers at most: its lines, and a line's
/// characters.
const MOST_LINES: usize = 3;
const MOST_LINE: usize = 200;

/// What a plugin's `tells` answered when it is none of what it may answer.
const UNTOLD: &str = "its answer is not up to three lines, each one line that is not blank, of 200 characters at \
     most";

/// The most a plugin's file weighs: what a text file of the home holds.
pub const MAX_PLUGIN_BYTES: usize = TEXT_FILE_KIB * 1_024;

/// Each plugin made from its text, or why the text makes none, by that
/// text.
type Made = HashMap<String, Result<Arc<Plugin>, String>>;

/// The plugins made, made once, and kept.
static MADE: LazyLock<Mutex<Made>> = LazyLock::new(Mutex::default);

/// A world's plugin: its manifest, every rule of it kept, whether it
/// exports `tells`, and its text.
#[derive(PartialEq, Eq)]
pub struct Plugin {
    id: Identifier,
    name: String,
    icon: String,
    tint: String,
    wakes: bool,
    things: bool,
    tells: bool,
    text: String,
}

/// The manifest as its author writes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Authored {
    format: String,
    id: Identifier,
    name: String,
    summary: String,
    version: String,
    icon: String,
    tint: String,
    #[serde(default)]
    wakes: bool,
    #[serde(default)]
    things: bool,
}

/// Why a plugin's one file is not a plugin: the first rule it breaks.
#[derive(Debug, thiserror::Error)]
enum PluginFileError {
    #[error("the plugin does not run: {0}")]
    Script(String),
    #[error("the plugin exports no manifest")]
    NoManifest,
    /// A manifest that does not survive as JSON, by where it stops being
    /// plain data: `manifest.icon`.
    #[error("{0} is not plain data: it does not survive as JSON")]
    NotPlainData(String),
    #[error("manifest is not a world plugin's manifest: {0}")]
    NotAManifest(serde_json::Error),
    #[error("manifest format must be \"{FORMAT}\"")]
    Format,
    #[error(transparent)]
    Member(#[from] MemberError),
    #[error(
        "{plugin} exports a function {function}: a plugin exports only began, rang, tells \
         and used"
    )]
    Function { plugin: String, function: String },
}

/// What one call's `world` works on: the time the call is given. Every
/// call of a plugin only reads.
struct Host {
    now: Now,
    /// What the plugin keeps, which no call reaches: nothing.
    storage: RefCell<Map<String, Value>>,
}

impl Plugin {
    /// The plugin `text`, its one file, makes, or why it makes none, in
    /// the words of the first rule it breaks: made once for each text, and
    /// kept. The script runs once, on an empty world that only reads, at
    /// the epoch, and its manifest is what it exports as `manifest`.
    ///
    /// # Errors
    ///
    /// The first rule it breaks: a script that does not run, exports no
    /// manifest of plain data or a function a world does not call, or a
    /// manifest that breaks a rule of its own.
    pub fn made(text: &str) -> Result<Arc<Self>, String> {
        let mut made = MADE.lock().unwrap_or_else(PoisonError::into_inner);

        if let Some(plugin) = made.get(text) {
            return plugin.clone();
        }

        let plugin = Self::new(text)
            .map(Arc::new)
            .map_err(|refusal| refusal.to_string());

        made.insert(text.to_owned(), plugin.clone());
        plugin
    }

    fn new(text: &str) -> Result<Self, PluginFileError> {
        let exports = p02_box::exports(text, &Host::new(Now::epoch()))
            .map_err(|failure| PluginFileError::Script(failure.to_string()))?;
        let authored = match exports.manifest {
            None => return Err(PluginFileError::NoManifest),
            Some(Err(place)) => return Err(PluginFileError::NotPlainData(place)),
            Some(Ok(manifest)) => Authored::read(manifest)?,
        };

        if let Some(function) = exports
            .functions
            .iter()
            .find(|function| !FUNCTIONS.contains(&function.as_str()))
        {
            return Err(PluginFileError::Function {
                plugin: authored.name,
                function: function.clone(),
            });
        }

        Ok(Self {
            id: authored.id,
            name: authored.name,
            icon: authored.icon,
            tint: authored.tint,
            wakes: authored.wakes,
            things: authored.things,
            tells: exports.functions.iter().any(|function| function == TELLS),
            text: text.to_owned(),
        })
    }

    #[must_use]
    pub fn id(&self) -> &Identifier {
        &self.id
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// A name of the page's own icons, which falls back for one it does not
    /// know.
    #[must_use]
    pub fn icon(&self) -> &str {
        &self.icon
    }

    /// The tint of the icon's tile, a name of the page's own as the icon is.
    #[must_use]
    pub fn tint(&self) -> &str {
        &self.tint
    }

    /// What the plugin tells `her`, in the place of id `place`, at `now`:
    /// up to three lines, each one line that is not blank, of 200
    /// characters at most; none when it exports no `tells`, or answers
    /// `undefined`, `null` or `[]`.
    ///
    /// # Errors
    ///
    /// Why the call failed, in a sentence naming the plugin and the call:
    /// it threw, refused, took too long or ran out of memory, or answered
    /// anything else.
    pub(crate) fn tells(
        &self,
        her: &Identifier,
        place: &Identifier,
        now: &Now,
    ) -> Result<Vec<String>, String> {
        if !self.tells {
            return Ok(Vec::new());
        }

        let failed = |why: &dyn fmt::Display| format!("{}'s tells failed: {why}", self.name);
        let answer = p02_box::call(
            &self.text,
            &Host::new(now.clone()),
            TELLS,
            &json!({"her": {"id": her, "place": place}}),
        )
        .map_err(|failure| failed(&failure))?;

        answer.ok().and_then(lines).ok_or_else(|| failed(&UNTOLD))
    }
}

/// Names the plugin alone: its text is long.
impl fmt::Debug for Plugin {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Plugin")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl Authored {
    /// The manifest `manifest`, the plain data a script exported, holds,
    /// what it says of itself held to the rules every script's manifest
    /// keeps.
    fn read(manifest: Value) -> Result<Self, PluginFileError> {
        let authored: Self =
            serde_json::from_value(manifest).map_err(PluginFileError::NotAManifest)?;

        if authored.format != FORMAT {
            return Err(PluginFileError::Format);
        }

        Itself {
            id: &authored.id,
            name: &authored.name,
            summary: &authored.summary,
            version: &authored.version,
            icon: &authored.icon,
            tint: &authored.tint,
        }
        .check()?;

        Ok(authored)
    }
}

impl Host {
    fn new(now: Now) -> Rc<Self> {
        Rc::new(Self {
            now,
            storage: RefCell::default(),
        })
    }
}

impl p02_box::Host for Host {
    const NAME: &'static str = "world";
    const MODULE: &'static str = "plugin.js";

    fn global<'js>(self: &Rc<Self>, ctx: &Ctx<'js>) -> rquickjs::Result<Object<'js>> {
        let world = Object::new(ctx.clone())?;

        world.set("time", p02_box::time(self, ctx)?)?;
        Ok(world)
    }

    fn storage(&self) -> RefMut<'_, Map<String, Value>> {
        self.storage.borrow_mut()
    }

    fn now(&self) -> &Now {
        &self.now
    }

    fn only_reads(&self) -> Option<&'static str> {
        Some("telling only reads")
    }
}

/// What `plugins` may do together, a line each, as the person is told it:
/// keep their own data, which every plugin does, then tell her what is
/// happening there when one exports `tells`, put things in her world when
/// one says `things`, and wake her when one says `wakes`. None for no
/// plugin.
#[must_use]
pub fn it_may(plugins: &[Arc<Plugin>]) -> Vec<String> {
    let keep = match plugins {
        [] => return Vec::new(),
        [_] => "Keep its own data",
        _ => "Keep their own data",
    };
    let any = |does: fn(&Plugin) -> bool| plugins.iter().any(|plugin| does(plugin));

    [
        (true, keep),
        (
            any(|plugin| plugin.tells),
            "Tell her what is happening there",
        ),
        (any(|plugin| plugin.things), "Put things in her world"),
        (
            any(|plugin| plugin.wakes),
            "Wake her when something happens",
        ),
    ]
    .into_iter()
    .filter(|(may, _)| *may)
    .map(|(_, line)| line.to_owned())
    .collect()
}

/// The lines `answer`, what a plugin's `tells` answered, tells her: none
/// for `null` or `[]`; else up to three, each one line that is not blank,
/// of 200 characters at most. None at all for anything else.
fn lines(answer: Value) -> Option<Vec<String>> {
    match answer {
        Value::Null => Some(Vec::new()),
        Value::Array(lines) if lines.len() <= MOST_LINES => lines
            .into_iter()
            .map(|line| match line {
                Value::String(line) if is_one_line(&line) && line.chars().count() <= MOST_LINE => {
                    Some(line)
                }
                _ => None,
            })
            .collect(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;
    use jiff::tz::TimeZone;
    use p02_core::{Begins, Calendar, Timestamp, WallClock};

    use super::*;

    /// The globals of a script beside `world`: the language as QuickJS has
    /// it.
    const LANGUAGE: &str = "
        AggregateError Array ArrayBuffer AsyncDisposableStack Atomics BigInt BigInt64Array
        BigUint64Array Boolean DataView Date DisposableStack Error EvalError FinalizationRegistry
        Float16Array Float32Array Float64Array Function Infinity Int16Array Int32Array Int8Array
        InternalError Iterator JSON Map Math NaN Number Object Promise Proxy RangeError
        ReferenceError Reflect RegExp Set SharedArrayBuffer String SuppressedError Symbol
        SyntaxError TypeError URIError Uint16Array Uint32Array Uint8Array Uint8ClampedArray WeakMap
        WeakRef WeakSet decodeURI decodeURIComponent encodeURI encodeURIComponent escape eval
        globalThis isFinite isNaN parseFloat parseInt queueMicrotask undefined unescape
    ";

    /// The Barge's manifest, each of `members` in the place of its own, or
    /// taken away when it is null.
    fn manifest(members: &Value) -> Value {
        let mut manifest = json!({
            "format": "project02.world-plugin.v1",
            "id": "barge",
            "name": "The Barge",
            "summary": "Supplies at the quay every week",
            "version": "1.0.0",
            "icon": "box",
            "tint": "brown",
        });

        for (member, value) in members.as_object().unwrap() {
            if value.is_null() {
                manifest.as_object_mut().unwrap().remove(member);
            } else {
                manifest[member] = value.clone();
            }
        }

        manifest
    }

    /// A plugin's one file: `manifest`, then `script`.
    fn file(manifest: &Value, script: &str) -> String {
        format!("export const manifest = {manifest};\n\n{script}\n")
    }

    fn made(members: &Value, script: &str) -> Arc<Plugin> {
        Plugin::made(&file(&manifest(members), script)).unwrap()
    }

    #[test]
    fn a_plugin_is_made_from_its_file_or_refused_for_the_first_rule_it_breaks() {
        let barge = file(
            &manifest(&json!({})),
            "export const quays = ['North', 'South'];
             export function began() {}
             export function rang(ring) {}
             export function tells({ her }) {}
             export function used({ her, thing }) {}",
        );
        let made = Plugin::made(&barge).unwrap();

        assert_eq!(
            (made.id().as_str(), made.name(), made.icon(), made.tint()),
            ("barge", "The Barge", "box", "brown")
        );
        assert!(Arc::ptr_eq(&made, &Plugin::made(&barge).unwrap()));

        let manifested = |members: Value| file(&manifest(&members), "");
        let not_a_manifest = "manifest is not a world plugin's manifest";

        for (file, refusal) in [
            (
                manifested(json!({"colour": "red"})),
                format!("{not_a_manifest}: unknown field `colour`"),
            ),
            (
                manifested(json!({"summary": null})),
                format!("{not_a_manifest}: missing field `summary`"),
            ),
            (
                manifested(json!({"id": "2b"})),
                format!("{not_a_manifest}: not an identifier"),
            ),
            (
                manifested(json!({"things": "yes"})),
                format!("{not_a_manifest}: invalid type: string \"yes\", expected a boolean"),
            ),
            (
                manifested(json!({"format": "project02.app.v1"})),
                "manifest format must be \"project02.world-plugin.v1\"".to_owned(),
            ),
            (
                manifested(json!({"id": "Barge"})),
                "manifest id must be in lowercase".to_owned(),
            ),
            (
                manifested(json!({"name": " "})),
                "manifest name must not be blank".to_owned(),
            ),
            (
                manifested(json!({"summary": "Two\nlines"})),
                "manifest summary must be one line that is not blank".to_owned(),
            ),
            (
                manifested(json!({"version": "1.01.0"})),
                "manifest version must be three numbers with dots, such as 1.0.0".to_owned(),
            ),
            (
                manifested(json!({"icon": " "})),
                "manifest icon must not be blank".to_owned(),
            ),
            (
                manifested(json!({"tint": ""})),
                "manifest tint must not be blank".to_owned(),
            ),
            (
                file(&manifest(&json!({})), "export function tels() {}"),
                "The Barge exports a function tels: a plugin exports only began, rang, tells and \
                 used"
                    .to_owned(),
            ),
            (
                file(&manifest(&json!({})), "export function tells( {"),
                "the plugin does not run: it threw SyntaxError: ".to_owned(),
            ),
            (
                file(&manifest(&json!({})), "throw new Error('not today');"),
                "the plugin does not run: it threw Error: not today".to_owned(),
            ),
            (
                file(&manifest(&json!({})), "import { tide } from 'sea';"),
                "the plugin does not run: it threw ReferenceError: could not load module 'sea'"
                    .to_owned(),
            ),
            (
                "export function tells() {}".to_owned(),
                "the plugin exports no manifest".to_owned(),
            ),
            (
                format!(
                    "export const manifest = {{...{}, icon: undefined}};",
                    manifest(&json!({}))
                ),
                "manifest.icon is not plain data: it does not survive as JSON".to_owned(),
            ),
        ] {
            let refused = Plugin::made(&file).unwrap_err();

            assert!(refused.starts_with(&refusal), "{refused}");
        }
    }

    #[test]
    fn what_plugins_may_do_is_said_a_line_each_once_in_order() {
        let barge = made(&json!({}), "export function tells() {}");
        let fishing = made(
            &json!({"id": "fishing", "things": true}),
            "export function used() {}",
        );
        let weather = made(
            &json!({"id": "weather", "wakes": true, "things": false}),
            "export function rang() {}",
        );

        assert_eq!(it_may(&[]), Vec::<String>::new());
        assert_eq!(
            it_may(&[Arc::clone(&barge)]),
            ["Keep its own data", "Tell her what is happening there"]
        );
        assert_eq!(
            it_may(&[Arc::clone(&fishing)]),
            ["Keep its own data", "Put things in her world"]
        );
        assert_eq!(
            it_may(&[weather, fishing, barge]),
            [
                "Keep their own data",
                "Tell her what is happening there",
                "Put things in her world",
                "Wake her when something happens",
            ]
        );
    }

    /// A call reaches the language and `world`, and `world` holds the time
    /// alone, read in her world's calendar where the person is.
    #[test]
    fn a_call_reaches_the_language_and_world_time_and_nothing_else_in_her_worlds_calendar() {
        let language: Vec<&str> = LANGUAGE.split_whitespace().collect();
        let barge = made(
            &json!({}),
            &format!(
                "const language = {};
                export async function tells() {{
                    const globals = Object.getOwnPropertyNames(globalThis);
                    const beside = globals.filter(name => !language.includes(name));
                    const missing = language.filter(name => !globals.includes(name));
                    const parts = Object.entries(world)
                        .map(([name, part]) => `${{name}}: ${{Object.keys(part).join(' ')}}`);
                    const imported = await import('./weather.js').then(() => 'loaded', String);
                    const {{year, month, day, hour, minute, countsYears}} = world.time.local();

                    return [
                        `beside the language: ${{beside.join(' ')}}; missing: ${{missing.length}}`,
                        `${{parts.join('; ')}}; importing: ${{imported}}`,
                        `${{year}}-${{month}}-${{day}} ${{hour}}:${{minute}}, years: ${{countsYears}}`,
                    ];
                }}",
                json!(language)
            ),
        );
        let now = Now::new(
            Timestamp::new("2026-03-07T17:00:00.000Z").unwrap(),
            WallClock::new(
                TimeZone::get("America/New_York").unwrap(),
                Calendar::begun(Begins::new(3, 21, Some(212)).unwrap(), date(2026, 3, 7)),
            ),
        );
        let id = |id: &str| Identifier::new(id).unwrap();

        assert_eq!(
            barge.tells(&id("wren"), &id("canal"), &now),
            Ok(vec![
                "beside the language: world; missing: 0".to_owned(),
                "time: now local at next; importing: ReferenceError: could not load module \
                 'weather.js'"
                    .to_owned(),
                "212-3-21 12:0, years: true".to_owned(),
            ])
        );
    }
}
