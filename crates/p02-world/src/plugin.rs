//! A world's plugin: its one file, a script that exports its manifest
//! beside any of the functions a world calls, made once for each text and
//! kept, so a broken one is refused with its world's package; and each call
//! a world makes of it, on the `world` its host gives the call.

use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use p02_box::{Answer, Itself, MemberError, Now, is_one_line};
use p02_contracts::TEXT_FILE_KIB;
use p02_shared::Identifier;
use serde::Deserialize;
use serde_json::Value;

use crate::host::Host;
use crate::kept::Kept;

/// The format of a world plugin's manifest.
const FORMAT: &str = "project02.world-plugin.v1";

/// The functions a world calls, the only ones a plugin exports.
const FUNCTIONS: [&str; 4] = [BEGAN, RANG, TELLS, USED];
pub(crate) const BEGAN: &str = "began";
pub(crate) const RANG: &str = "rang";
pub(crate) const TELLS: &str = "tells";
pub(crate) const USED: &str = "used";

/// Why a call that tells her, or makes a plugin, only reads.
pub(crate) const TELLING: &str = "telling only reads";

/// What a plugin's `tells` answers at most: its lines, and a line's
/// characters, as many as the line its `used` answers holds.
const MOST_LINES: usize = 3;
const MOST_LINE: usize = 200;

/// What a plugin's `tells` answered when it is none of what it may answer.
const UNTOLD: &str = "its answer is not up to three lines, each one line that is not blank, of 200 characters at \
     most";

/// What a plugin's `used` answered when it is none of what it may answer.
const UNSAID: &str = "its answer is not one line that is not blank, of 200 characters at most";

/// The most a plugin's file weighs: what a text file of the home holds.
pub const MAX_PLUGIN_BYTES: usize = TEXT_FILE_KIB * 1_024;

/// Each plugin made from its text, or why the text makes none, by that
/// text.
type Made = HashMap<String, Result<Arc<Plugin>, String>>;

/// The plugins made, made once, and kept.
static MADE: LazyLock<Mutex<Made>> = LazyLock::new(Mutex::default);

/// A world's plugin: its manifest, every rule of it kept, which of the
/// functions a world calls it exports, and its text.
#[derive(PartialEq, Eq)]
pub struct Plugin {
    id: Identifier,
    name: String,
    summary: String,
    version: String,
    icon: String,
    tint: String,
    wakes: bool,
    things: bool,
    functions: Vec<&'static str>,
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

        let plugin = Self::new(text).map(Arc::new);

        made.insert(text.to_owned(), plugin.clone());
        plugin
    }

    /// The plugin `text` makes, or why it makes none, as [`Plugin::made`]
    /// says it, made anew and kept nowhere: a file looked at is no plugin of
    /// any world.
    pub(crate) fn new(text: &str) -> Result<Self, String> {
        Self::make(text).map_err(|refusal| refusal.to_string())
    }

    fn make(text: &str) -> Result<Self, PluginFileError> {
        let empty = Host::new(
            Now::epoch(),
            Some(TELLING),
            Kept::default(),
            Vec::new(),
            None,
        );
        let exports = p02_box::exports(text, &empty)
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
            summary: authored.summary,
            version: authored.version,
            icon: authored.icon,
            tint: authored.tint,
            wakes: authored.wakes,
            things: authored.things,
            functions: FUNCTIONS
                .into_iter()
                .filter(|function| exports.functions.iter().any(|named| named == function))
                .collect(),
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

    #[must_use]
    pub fn summary(&self) -> &str {
        &self.summary
    }

    #[must_use]
    pub fn version(&self) -> &str {
        &self.version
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

    /// Whether its manifest says it puts things in her world.
    pub(crate) fn puts_things(&self) -> bool {
        self.things
    }

    /// Whether its manifest says it wakes her: its rings then give her a
    /// moment of her own.
    #[must_use]
    pub fn wakes(&self) -> bool {
        self.wakes
    }

    /// Whether it exports `function`, one of those a world calls.
    pub(crate) fn exports(&self, function: &str) -> bool {
        self.functions.contains(&function)
    }

    /// What its `function` answers `argument`, called on `host`.
    ///
    /// # Errors
    ///
    /// Why the call failed, as [`Plugin::failed`] says it: it threw,
    /// refused, took too long or ran out of memory.
    pub(crate) fn call(
        &self,
        function: &str,
        host: &Rc<Host>,
        argument: &Value,
    ) -> Result<Answer, String> {
        p02_box::call(&self.text, host, function, argument)
            .map_err(|failure| self.failed(function, &failure))
    }

    /// That its call of `function` failed, for `why`, in a sentence naming
    /// it and the call.
    pub(crate) fn failed(&self, function: &str, why: &dyn fmt::Display) -> String {
        format!("{}'s {function} failed: {why}", self.name)
    }

    /// What its `tells` tells her, called on `host` with `argument`: up to
    /// three lines, each one line that is not blank, of 200 characters at
    /// most; none when it answers `undefined`, `null` or `[]`.
    ///
    /// # Errors
    ///
    /// Why the call failed, in a sentence naming the plugin and the call:
    /// it threw, refused, took too long or ran out of memory, or answered
    /// anything else.
    pub(crate) fn tells(&self, host: &Rc<Host>, argument: &Value) -> Result<Vec<String>, String> {
        self.call(TELLS, host, argument)?
            .ok()
            .and_then(lines)
            .ok_or_else(|| self.failed(TELLS, &UNTOLD))
    }

    /// What its `used` answers her use of a thing of its, called on `host`
    /// with `argument`: a line that is not blank, of 200 characters at
    /// most; none when it answers `undefined` or `null`.
    ///
    /// # Errors
    ///
    /// Why the call failed, in a sentence naming the plugin and the call:
    /// it threw, refused, took too long or ran out of memory, or answered
    /// anything else.
    pub(crate) fn used(&self, host: &Rc<Host>, argument: &Value) -> Result<Option<String>, String> {
        self.call(USED, host, argument)?
            .ok()
            .and_then(|answer| match answer {
                Value::Null => Some(None),
                answer => told(answer).map(Some),
            })
            .ok_or_else(|| self.failed(USED, &UNSAID))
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
            any(|plugin| plugin.exports(TELLS)),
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
/// for `null` or `[]`; else up to three, each a line as [`told`] takes it.
/// None at all for anything else.
fn lines(answer: Value) -> Option<Vec<String>> {
    match answer {
        Value::Null => Some(Vec::new()),
        Value::Array(lines) if lines.len() <= MOST_LINES => lines.into_iter().map(told).collect(),
        _ => None,
    }
}

/// The line `answer` is, when it is one line that is not blank, of 200
/// characters at most.
fn told(answer: Value) -> Option<String> {
    match answer {
        Value::String(line) if is_one_line(&line) && line.chars().count() <= MOST_LINE => {
            Some(line)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;
    use jiff::tz::TimeZone;
    use p02_core::{Begins, Calendar, Timestamp, WallClock};
    use serde_json::json;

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
        assert_eq!(
            (made.summary(), made.version()),
            ("Supplies at the quay every week", "1.0.0")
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

    /// A call reaches the language and `world`, which holds what its plugin
    /// keeps, the time, read in her world's calendar where the person is,
    /// and the things of her world.
    #[test]
    fn a_call_reaches_the_language_and_world_and_nothing_else_and_reads_her_worlds_calendar() {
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
        let host = Host::new(now, Some(TELLING), Kept::default(), Vec::new(), None);

        assert_eq!(
            barge.tells(&host, &json!({"her": {"id": "wren", "place": "canal"}})),
            Ok(vec![
                "beside the language: world; missing: 0".to_owned(),
                "storage: get set remove; rings: set cancel list; time: now local at next; \
                 things: put take list; importing: ReferenceError: could not load module \
                 'weather.js'"
                    .to_owned(),
                "212-3-21 12:0, years: true".to_owned(),
            ])
        );
    }
}
