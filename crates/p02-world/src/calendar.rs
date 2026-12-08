//! A world's calendar, as the world keeps it among its files in the home,
//! beside its own file: `calendar.json`, written once, the first time the
//! world is asked for it with a package that says the date it begins, and
//! never changed. Asking for it neither makes the living world nor puts
//! anyone in it.

use jiff::civil::Date;
use p02_contracts::{LeasedFiles, StoreError};
use p02_core::Calendar;
use serde_json::json;

use crate::definition::WorldDefinition;

const CALENDAR: &str = "calendar.json";

/// The calendar of the world `files` keep: the one they keep; else, when
/// its `package` is here and says the date the world begins, the calendar
/// made from that and `today`, the person's date, kept from then on; else
/// the person's own, and nothing is kept, so that a package that says the
/// date later sets it then. A file that does not read is taken as absent.
///
/// # Errors
///
/// The store's, when it fails.
pub fn calendar(
    files: &mut dyn LeasedFiles,
    package: Option<&WorldDefinition>,
    today: Date,
) -> Result<Calendar, StoreError> {
    let kept = files
        .read_json(CALENDAR)?
        .and_then(|kept| serde_json::from_value(kept).ok());

    if let Some(kept) = kept {
        return Ok(kept);
    }

    let Some(begins) = package.and_then(|package| package.begins) else {
        return Ok(Calendar::THEIRS);
    };
    let made = Calendar::begun(begins, today);

    files.write_json(CALENDAR, &json!(made))?;
    Ok(made)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use jiff::civil::date;
    use p02_core::Begins;
    use serde_json::Value;

    use super::*;

    /// A world's files in memory, its documents alone.
    #[derive(Debug, Default)]
    struct Files(BTreeMap<String, Value>);

    impl LeasedFiles for Files {
        fn read_json(&self, path: &str) -> Result<Option<Value>, StoreError> {
            Ok(self.0.get(path).cloned())
        }

        fn read_jsonl(&self, _: &str) -> Result<Vec<Value>, StoreError> {
            unreachable!("a calendar is a document")
        }

        fn count_jsonl(&self, _: &str) -> Result<u64, StoreError> {
            unreachable!("a calendar is a document")
        }

        fn read_text(&self, _: &str) -> Result<Option<String>, StoreError> {
            unreachable!("a calendar is a document")
        }

        fn write_json(&mut self, path: &str, value: &Value) -> Result<(), StoreError> {
            self.0.insert(path.to_owned(), value.clone());
            Ok(())
        }

        fn append_jsonl(&mut self, _: &str, _: &Value) -> Result<(), StoreError> {
            unreachable!("a calendar is a document")
        }

        fn write_text(&mut self, _: &str, _: &str) -> Result<(), StoreError> {
            unreachable!("a calendar is a document")
        }

        fn remove(&mut self, _: &str) -> Result<(), StoreError> {
            unreachable!("a calendar is never removed")
        }
    }

    /// The Port's package, saying `begins` when it is an object.
    fn port(begins: &Value) -> WorldDefinition {
        let mut package = json!({
            "id": "the-port",
            "name": "The Port",
            "places": [{"id": "flat", "name": "The Flat"}],
        });

        if begins.is_object() {
            package["begins"] = begins.clone();
        }

        WorldDefinition::from_value(&package).unwrap()
    }

    /// While no package at hand says the date its world begins, the world
    /// is in the person's calendar and keeps none; the first that says one
    /// sets its calendar, made on the person's date that day, and from then
    /// on it is the same on any later day, whatever its package says. A
    /// file that does not read is taken as absent.
    #[test]
    fn a_world_keeps_the_calendar_the_first_package_that_says_its_date_gives_it() {
        let mut files = Files::default();
        let (first, later) = (date(2026, 3, 7), date(2026, 9, 1));
        let begins = json!({"month": 3, "day": 21, "year": 212});
        let undated = port(&Value::Null);

        for package in [None, Some(&undated)] {
            assert_eq!(
                calendar(&mut files, package, first).unwrap(),
                Calendar::THEIRS
            );
        }

        assert!(files.0.is_empty());

        let made = calendar(&mut files, Some(&port(&begins)), first).unwrap();

        assert_eq!(
            made,
            Calendar::begun(Begins::new(3, 21, Some(212)).unwrap(), first)
        );

        for package in [
            None,
            Some(undated),
            Some(port(&begins)),
            Some(port(&json!({"month": 1, "day": 1}))),
        ] {
            assert_eq!(calendar(&mut files, package.as_ref(), later).unwrap(), made);
        }

        files.0.insert(
            CALENDAR.to_owned(),
            json!({"weeks": "many", "countsYears": true}),
        );

        assert_eq!(calendar(&mut files, None, later).unwrap(), Calendar::THEIRS);
    }
}
