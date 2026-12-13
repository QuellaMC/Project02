//! Sevenlock as a test has it: its package as the app comes with it, the
//! files of its living world in memory, Wren and Mira living there, and
//! each moment the one her clock reads in the person's time zone, whatever
//! zone the machine is in.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use jiff::civil::{DateTime, date};
use p02_characters::discover_worlds;
use p02_contracts::{LeasedFiles, StoreError};
use p02_core::{Begins, Calendar, Timestamp, where_they_are};
use p02_shared::Identifier;
use p02_world::{LivingWorld, Thing, WorldDefinition, next_wake};
use serde_json::Value;

/// Sevenlock as the app comes with it, found as the daemon finds it in a
/// home of no worlds of its own.
static SEVENLOCK: LazyLock<WorldDefinition> = LazyLock::new(|| {
    let home = tempfile::tempdir().unwrap();

    discover_worlds(home.path())
        .find(&Identifier::new("sevenlock").unwrap())
        .unwrap()
        .clone()
});

/// The files of a living world, in memory: each document a value, and each
/// log its lines.
#[derive(Debug, Default)]
pub(crate) struct Files {
    documents: BTreeMap<String, Value>,
    logs: BTreeMap<String, Vec<Value>>,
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

    fn read_text(&self, _: &str) -> Result<Option<String>, StoreError> {
        Ok(None)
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
        unreachable!("nothing of Sevenlock is removed")
    }
}

pub(crate) fn wren() -> Identifier {
    Identifier::new("wren").unwrap()
}

pub(crate) fn mira() -> Identifier {
    Identifier::new("mira").unwrap()
}

/// The moment her clock in Sevenlock reads `hers`, where the person is: in
/// the calendar its first read sets, on Saturday, 7 March 2026, which is
/// then its first day, Saturday, 21 March 212.
pub(crate) fn at(hers: DateTime) -> Timestamp {
    let calendar = Calendar::begun(Begins::new(3, 21, Some(212)).unwrap(), date(2026, 3, 7));
    let theirs = calendar.theirs(hers).to_zoned(where_they_are()).unwrap();

    Timestamp::from_unix_millis(theirs.timestamp().as_millisecond()).unwrap()
}

/// Nine in the morning of Sevenlock's first day, when each test first reads
/// it.
pub(crate) fn first_morning() -> Timestamp {
    at(date(212, 3, 21).at(9, 0, 0, 0))
}

/// Sevenlock as `files` keep it, read for `her` at `now`, Wren and Mira
/// living there: each of its plugins that has not begun begins, and each
/// ring due by then rings, none of them failing.
pub(crate) fn read(files: &mut Files, her: &Identifier, now: &Timestamp) -> LivingWorld {
    let world =
        LivingWorld::read(files, Some(&SEVENLOCK), her, None, &[wren(), mira()], now).unwrap();

    assert!(world.passed_over().is_empty(), "{:?}", world.passed_over());
    world
}

/// What Sevenlock's plugin of id `plugin` tells `her` at `now`: nothing when
/// it tells her nothing.
pub(crate) fn told(
    files: &mut Files,
    her: &Identifier,
    plugin: &str,
    now: &Timestamp,
) -> Vec<String> {
    let mut world = read(files, her, now);
    let told = world.tells(files, now).unwrap();

    assert!(world.passed_over().is_empty(), "{:?}", world.passed_over());
    told.into_iter()
        .find(|(id, _)| id.as_str() == plugin)
        .map(|(_, lines)| lines)
        .unwrap_or_default()
}

/// `her` goes to the quay at `now` and uses the thing called `thing` there:
/// what the plugin that put it answers her, if anything.
pub(crate) fn use_at_the_quay(
    files: &mut Files,
    her: &Identifier,
    thing: &str,
    now: &Timestamp,
) -> Option<String> {
    let mut world = read(files, her, now);

    world.go(files, "quay", now).unwrap();

    let used = world.use_thing(files, thing, now).unwrap();

    assert!(world.passed_over().is_empty(), "{:?}", world.passed_over());
    used.then
}

/// What is at the quay at `now`, as the person's look finds it, in the
/// order it came.
pub(crate) fn at_the_quay(files: &mut Files, now: &Timestamp) -> Vec<Thing> {
    let view = read(files, &wren(), now).view(files, None, now).unwrap();

    view.places
        .into_iter()
        .find(|(place, _)| place.id().as_str() == "quay")
        .unwrap()
        .1
}

/// When a plugin of Sevenlock next wakes `her`, as `files` keep it.
pub(crate) fn wakes(files: &Files, her: &Identifier) -> Option<Timestamp> {
    next_wake(files, Some(&SEVENLOCK), her).unwrap()
}
