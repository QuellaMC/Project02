//! A phone's world of the test's own: apps written in the tests, the
//! plugin store's files held in memory, and a clock that reads one moment.

use std::collections::BTreeMap;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use jiff::tz::TimeZone;
use p02_contracts::{LeasedFiles, StoreError};
use p02_core::{AppNames, Calendar, MessageId, Timestamp, WallClock};
use p02_phone::{Acted, Acting, App, Chats, Now, Phone, PhoneError};
use p02_wire::HistoryMessage;
use serde_json::{Map, Value, json};

/// Far past every limit a call runs under.
const WAIT: Duration = Duration::from_secs(60);

/// The files of a plugin store, in memory: each document a value, each
/// text file its text, how many times one was written or removed, and the
/// one path whose writes fail, when a test names one.
#[derive(Debug, Default)]
pub(crate) struct Files {
    pub(crate) documents: BTreeMap<String, Value>,
    pub(crate) texts: BTreeMap<String, String>,
    pub(crate) writes: usize,
    pub(crate) unwritable: Option<&'static str>,
}

impl LeasedFiles for Files {
    fn read_json(&self, path: &str) -> Result<Option<Value>, StoreError> {
        Ok(self.documents.get(path).cloned())
    }

    fn read_jsonl(&self, _: &str) -> Result<Vec<Value>, StoreError> {
        unreachable!("the phone keeps no log")
    }

    fn count_jsonl(&self, _: &str) -> Result<u64, StoreError> {
        unreachable!("the phone keeps no log")
    }

    fn read_text(&self, path: &str) -> Result<Option<String>, StoreError> {
        Ok(self.texts.get(path).cloned())
    }

    fn write_json(&mut self, path: &str, value: &Value) -> Result<(), StoreError> {
        if self.unwritable == Some(path) {
            return Err(StoreError::Store("the disk is full".into()));
        }

        self.documents.insert(path.to_owned(), value.clone());
        self.writes += 1;
        Ok(())
    }

    fn append_jsonl(&mut self, _: &str, _: &Value) -> Result<(), StoreError> {
        unreachable!("the phone keeps no log")
    }

    fn write_text(&mut self, path: &str, text: &str) -> Result<(), StoreError> {
        self.texts.insert(path.to_owned(), text.to_owned());
        self.writes += 1;
        Ok(())
    }

    fn remove(&mut self, path: &str) -> Result<(), StoreError> {
        self.documents.remove(path);
        self.texts.remove(path);
        self.writes += 1;
        Ok(())
    }
}

/// The conversation between her and the person as a test has it: the apps
/// that carry her messages, every message of it, oldest first, and the
/// newest message of hers the person read, and when.
#[derive(Debug)]
pub(crate) struct Talk {
    pub(crate) apps: AppNames,
    pub(crate) messages: Vec<HistoryMessage>,
    pub(crate) read: Option<(MessageId, Timestamp)>,
}

impl Chats for Talk {
    fn apps(&self) -> AppNames {
        self.apps.clone()
    }

    fn newest(&self, app: &str, count: usize) -> Vec<HistoryMessage> {
        let there: Vec<HistoryMessage> = self
            .messages
            .iter()
            .filter(|message| message.app == app)
            .cloned()
            .collect();

        there[there.len().saturating_sub(count)..].to_vec()
    }

    fn read(&self) -> Option<(MessageId, Timestamp)> {
        self.read.clone()
    }
}

/// Messages alone carries her messages, and nothing was said in it yet.
pub(crate) fn quiet() -> Talk {
    Talk {
        apps: AppNames::new([]),
        messages: Vec::new(),
        read: None,
    }
}

/// Noon in New York on Saturday 7 March 2026, the day before its clocks go
/// forward an hour at 2 AM.
pub(crate) fn now() -> Now {
    at("2026-03-07T17:00:00.000Z")
}

/// `moment` in New York.
pub(crate) fn at(moment: &str) -> Now {
    in_zone(moment, "America/New_York")
}

/// `moment` where the person is in `zone`, of a character in no world of
/// her own.
pub(crate) fn in_zone(moment: &str, zone: &str) -> Now {
    Now::new(
        Timestamp::new(moment).unwrap(),
        WallClock::new(TimeZone::get(zone).unwrap(), Calendar::THEIRS),
    )
}

/// `moment` in milliseconds since the epoch.
pub(crate) fn millis(moment: &str) -> i64 {
    Timestamp::new(moment).unwrap().unix_millis()
}

/// The manifest of Notes, which opens on its one view and does not wake
/// her, with `fields` in place of its own and without those `fields` sets
/// to `null`.
pub(crate) fn manifest(fields: &Value) -> Value {
    let mut manifest = json!({
        "format": "project02.app.v1",
        "id": "notes",
        "name": "Notes",
        "summary": "What she writes down",
        "version": "1.0.0",
        "icon": "notebook",
        "tint": "orange",
        "wakes": false,
        "views": [{"id": "all", "title": "All", "icon": "doc"}],
        "opensOn": "all",
        "actions": [],
    });

    for (field, value) in fields.as_object().unwrap() {
        if value.is_null() {
            manifest.as_object_mut().unwrap().remove(field);
        } else {
            manifest[field] = value.clone();
        }
    }

    manifest
}

/// An app's one file: `script`, exporting `manifest` beside it.
pub(crate) fn text(manifest: &Value, script: &str) -> String {
    format!("export const manifest = {manifest};\n\n{script}")
}

/// A view of this `id` and `title`.
pub(crate) fn view(id: &str, title: &str) -> Value {
    json!({"id": id, "title": title, "icon": "doc"})
}

/// Actions of these `names`, each shown on the view `all` and taking any
/// object.
pub(crate) fn actions(names: &[&str]) -> Value {
    names
        .iter()
        .map(|name| {
            json!({
                "name": name,
                "description": "Something to do.",
                "did": format!("Did {name}"),
                "view": "all",
                "input": {"type": "object"},
            })
        })
        .collect()
}

/// The app `script` makes with the manifest of Notes and `fields`.
pub(crate) fn app(fields: &Value, script: &str) -> App {
    App::new(&text(&manifest(fields), script)).unwrap()
}

pub(crate) fn input(value: &Value) -> Map<String, Value> {
    value.as_object().unwrap().clone()
}

/// What `phone`'s `app` did of `action` on `given` at `now`, an action
/// that asks its host nothing: [`Phone::act`] on no exchanges.
pub(crate) fn took(
    phone: &Phone,
    files: &mut dyn LeasedFiles,
    app: &str,
    action: &str,
    given: &Value,
    now: &Now,
) -> Result<Acted, PhoneError> {
    phone
        .act(files, &quiet(), app, action, &input(given), &[], now)
        .map(|acting| match acting {
            Acting::Acted(acted) => acted,
            Acting::Asks(ask) => panic!("{app} asks for {ask:?}"),
        })
}

/// What `work` returns, on a thread of its own: a limit that broke fails
/// the test instead of hanging it.
pub(crate) fn bounded<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    let (sender, receiver) = mpsc::channel();

    thread::spawn(move || sender.send(work()));
    receiver
        .recv_timeout(WAIT)
        .expect("the call stopped within its limits")
}
