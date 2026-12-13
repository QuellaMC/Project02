//! The Calendar every phone comes with, used through the phone's own calls
//! in New York, whose clocks go forward an hour on Sunday 8 March 2026.

use jiff::civil::date;
use jiff::tz::TimeZone;
use p02_core::{Begins, Calendar, Timestamp, WallClock};
use p02_phone::{Now, Phone, SetRing};
use serde_json::{Value, json};

use crate::support::{Files, at, millis, now, quiet, took};

fn phone() -> &'static Phone {
    Phone::bundled().unwrap()
}

/// What the Calendar answers `action` on `given` at `now`, or the sentence
/// it is refused in.
fn act(files: &mut Files, action: &str, given: &Value, now: &Now) -> Result<Value, String> {
    took(phone(), files, "calendar", action, given, now)
        .map(|acted| acted.answer)
        .map_err(|refused| refused.to_string())
}

/// What the Calendar shows at `now`.
fn look(files: &Files, now: &Now) -> Value {
    serde_json::to_value(
        phone()
            .look(files, &quiet(), "calendar", "calendar", now)
            .unwrap(),
    )
    .unwrap()
}

/// The rings set on the phone, soonest first, as the Calendar's file keeps
/// them.
fn rings(files: &Files) -> Value {
    phone()
        .rings(files)
        .unwrap()
        .iter()
        .map(|set| serde_json::to_value(&set.ring).unwrap())
        .collect()
}

/// Tells her the rings due at `moment`.
fn tell(files: &mut Files, moment: &str) {
    let due: Vec<SetRing> = phone()
        .rings(files)
        .unwrap()
        .into_iter()
        .filter(|set| set.ring.at().unix_millis() <= millis(moment))
        .collect();
    let failures = phone().told(files, &due, &at(moment)).unwrap();

    assert!(failures.is_empty(), "{failures:?}");
}

/// Noon on Saturday 7 March 2026 in New York, in the calendar of a world
/// that `begins` on a date: Saturday 4 April, the Saturday nearest to the
/// 7th.
fn hers(begins: Option<Begins>) -> Now {
    Now::new(
        Timestamp::new("2026-03-07T17:00:00.000Z").unwrap(),
        WallClock::new(
            TimeZone::get("America/New_York").unwrap(),
            Calendar::begun(begins.unwrap(), date(2026, 3, 7)),
        ),
    )
}

#[test]
fn the_calendar_shows_the_month_it_is_what_today_holds_and_the_eight_soonest_days_after_it() {
    let mut files = Files::default();

    for (given, answer) in [
        (
            json!({"title": "Swim", "month": 3, "day": 7, "time": {"hour": 18, "minute": 0}}),
            json!({"id": "e1", "title": "Swim", "day": "Saturday, March 7, 2026", "time": "6:00 PM"}),
        ),
        (
            json!({"title": "Market", "month": 3, "day": 7}),
            json!({"id": "e2", "title": "Market", "day": "Saturday, March 7, 2026"}),
        ),
        (
            json!({"title": "Leap day", "month": 2, "day": 29}),
            json!({"id": "e3", "title": "Leap day", "day": "Tuesday, February 29, 2028"}),
        ),
        (
            json!({"title": "Birthday", "month": 1, "day": 5}),
            json!({"id": "e4", "title": "Birthday", "day": "Tuesday, January 5, 2027"}),
        ),
        (
            json!({"title": "Rent", "month": 4, "day": 1}),
            json!({"id": "e5", "title": "Rent", "day": "Wednesday, April 1, 2026"}),
        ),
        (
            json!({"title": "Concert", "month": 3, "day": 20}),
            json!({"id": "e6", "title": "Concert", "day": "Friday, March 20, 2026"}),
        ),
        (
            json!({
                "title": "Dentist", "year": 2026, "month": 3, "day": 9,
                "time": {"hour": 9, "minute": 30},
            }),
            json!({
                "id": "e7", "title": "Dentist", "day": "Monday, March 9, 2026", "time": "9:30 AM",
            }),
        ),
    ] {
        assert_eq!(act(&mut files, "add_event", &given, &now()), Ok(answer));
    }
    for day in 10..=13 {
        act(
            &mut files,
            "add_event",
            &json!({"title": "Run", "month": 3, "day": day}),
            &now(),
        )
        .unwrap();
    }
    for (given, refusal) in [
        (
            json!({"title": "Picnic", "month": 4, "day": 31}),
            "There is no April 31.",
        ),
        (
            json!({"title": "Picnic", "year": 2027, "month": 2, "day": 29}),
            "There is no February 29, 2027.",
        ),
        (
            json!({"title": "Picnic", "year": 2026, "month": 3, "day": 6}),
            "March 6, 2026 has passed.",
        ),
        (
            json!({"title": "Picnic\nby the lake", "month": 4, "day": 2}),
            "An event is one line that says what it is.",
        ),
    ] {
        assert_eq!(
            act(&mut files, "add_event", &given, &now()),
            Err(format!("Calendar: {refusal}"))
        );
    }

    let run = |id: &str, day: &str| json!({"id": id, "title": "Run", "value": day});

    assert_eq!(
        look(&files, &now()),
        json!({"items": [
            {"kind": "month", "name": "March", "year": "2026", "begins": 7, "days": 31,
             "today": 7, "marked": [7, 9, 10, 11, 12, 13, 20]},
            {"kind": "list", "header": "Today", "rows": [
                {"id": "e2", "title": "Market"},
                {"id": "e1", "title": "Swim", "value": "6:00 PM"},
            ]},
            {"kind": "list", "header": "Coming Up", "rows": [
                {"id": "e7", "title": "Dentist", "value": "Mon, Mar 9"},
                run("e8", "Tue, Mar 10"),
                run("e9", "Wed, Mar 11"),
                run("e10", "Thu, Mar 12"),
                run("e11", "Fri, Mar 13"),
                {"id": "e6", "title": "Concert", "value": "Fri, Mar 20"},
                {"id": "e5", "title": "Rent", "value": "Wed, Apr 1"},
                {"id": "e4", "title": "Birthday", "value": "Tue, Jan 5"},
            ]},
        ]})
    );
}

#[test]
fn an_event_with_a_time_to_come_rings_once_then_and_says_what_it_is_until_it_is_removed() {
    let mut files = Files::default();
    // 6 PM on Saturday, and 9:30 AM on Monday, once the clocks went forward.
    let swim = "2026-03-07T23:00:00.000Z";
    let dentist = "2026-03-09T13:30:00.000Z";

    for given in [
        json!({"title": "Swim", "month": 3, "day": 7, "time": {"hour": 18, "minute": 0}}),
        json!({"title": "Breakfast", "month": 3, "day": 7, "time": {"hour": 8, "minute": 0}}),
        json!({"title": "Dentist", "month": 3, "day": 9, "time": {"hour": 9, "minute": 30}}),
    ] {
        act(&mut files, "add_event", &given, &now()).unwrap();
    }

    assert_eq!(
        rings(&files),
        json!([
            {"id": "e1", "at": swim, "title": "Event", "body": "Swim"},
            {"id": "e3", "at": dentist, "title": "Event", "body": "Dentist"},
        ])
    );

    tell(&mut files, swim);

    assert_eq!(
        rings(&files),
        json!([{"id": "e3", "at": dentist, "title": "Event", "body": "Dentist"}])
    );
    assert_eq!(
        look(&files, &at(swim))["items"][1],
        json!({"kind": "list", "header": "Today", "rows": [
            {"id": "e2", "title": "Breakfast", "value": "8:00 AM"},
            {"id": "e1", "title": "Swim", "value": "6:00 PM"},
        ]})
    );
    assert_eq!(
        act(&mut files, "remove_event", &json!({"id": "e3"}), &at(swim)),
        Ok(json!({
            "id": "e3", "title": "Dentist", "day": "Monday, March 9, 2026", "time": "9:30 AM",
            "removed": true,
        }))
    );
    assert_eq!(rings(&files), json!([]));
    assert_eq!(
        look(&files, &at(swim))["items"][2],
        json!({"kind": "text", "header": "Coming Up", "text": "No Events"})
    );
    assert_eq!(
        act(&mut files, "remove_event", &json!({"id": "e3"}), &at(swim)),
        Err("Calendar: There is no event with the id \"e3\".".to_owned())
    );
}

#[test]
fn the_calendar_keeps_64_events_and_lets_go_of_what_lies_before_today_when_she_next_adds_one() {
    let mut files = Files::default();
    let sunday = at("2026-03-08T17:00:00.000Z");
    let swim = |day: u8| json!({"title": "Swim", "month": 3, "day": day});

    for _ in 0..64 {
        act(&mut files, "add_event", &swim(7), &now()).unwrap();
    }

    assert_eq!(
        act(&mut files, "add_event", &swim(8), &now()),
        Err(
            "Calendar: The calendar holds 64 events at most: remove one to add another.".to_owned()
        )
    );
    assert_eq!(
        act(&mut files, "add_event", &swim(8), &sunday).unwrap()["id"],
        "e65"
    );
    assert_eq!(
        look(&files, &sunday)["items"],
        json!([
            {"kind": "month", "name": "March", "year": "2026", "begins": 7, "days": 31,
             "today": 8, "marked": [8]},
            {"kind": "list", "header": "Today", "rows": [{"id": "e65", "title": "Swim"}]},
            {"kind": "text", "header": "Coming Up", "text": "No Events"},
        ])
    );
}

#[test]
fn in_a_calendar_of_her_own_the_month_its_title_and_her_days_are_hers_without_a_year_untold() {
    let heron = json!({
        "title": "The Heron comes in", "month": 4, "day": 9, "time": {"hour": 18, "minute": 0},
    });

    for (begins, said, year) in [
        (
            Begins::new(4, 7, Some(212)),
            "Thursday, April 9, 212",
            json!("212"),
        ),
        (Begins::new(4, 7, None), "Thursday, April 9", Value::Null),
    ] {
        let mut files = Files::default();
        let mut month = json!({
            "kind": "month", "name": "April", "begins": 3, "days": 30, "today": 4, "marked": [9],
        });

        if !year.is_null() {
            month["year"] = year;
        }

        assert_eq!(
            act(&mut files, "add_event", &heron, &hers(begins)),
            Ok(json!({
                "id": "e1", "title": "The Heron comes in", "day": said, "time": "6:00 PM",
            }))
        );
        // 6 PM on the person's Thursday 12 March, once the clocks went
        // forward.
        assert_eq!(
            rings(&files)[0]["at"],
            json!("2026-03-12T22:00:00.000Z"),
            "{said}"
        );
        assert_eq!(
            look(&files, &hers(begins)),
            json!({"items": [
                month,
                {"kind": "text", "header": "Today", "text": "No Events"},
                {"kind": "list", "header": "Coming Up", "rows": [
                    {"id": "e1", "title": "The Heron comes in", "value": "Thu, Apr 9"},
                ]},
            ]})
        );
    }
}
