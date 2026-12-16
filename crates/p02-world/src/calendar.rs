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
    use jiff::civil::date;
    use p02_contracts::MemoryFiles as Files;
    use p02_core::Begins;
    use serde_json::Value;

    use super::*;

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

        assert!(files.documents.is_empty());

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

        files.documents.insert(
            CALENDAR.to_owned(),
            json!({"weeks": "many", "countsYears": true}),
        );

        assert_eq!(calendar(&mut files, None, later).unwrap(), Calendar::THEIRS);
    }
}
