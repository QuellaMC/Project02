use jiff::civil::{DateTime, date};

use crate::support::{Files, at, read, told, wren};

fn begun(hers: DateTime) -> Files {
    let mut files = Files::default();

    read(&mut files, &wren(), &at(hers));
    files
}

fn weather(files: &mut Files, hers: DateTime) -> Vec<String> {
    told(files, &wren(), "weather", &at(hers))
}

#[test]
fn the_same_day_tells_the_same_weather_at_the_same_part_of_the_day() {
    let mut home = begun(date(212, 3, 21).at(9, 0, 0, 0));
    let mut other = begun(date(212, 3, 21).at(20, 30, 0, 0));
    let morning = weather(&mut home, date(212, 4, 2).at(10, 0, 0, 0));

    assert_eq!(morning.len(), 1, "{morning:?}");
    assert_eq!(
        weather(&mut home, date(212, 4, 2).at(11, 30, 0, 0)),
        morning
    );
    assert_eq!(
        weather(&mut other, date(212, 4, 2).at(10, 0, 0, 0)),
        morning
    );
    assert_ne!(weather(&mut home, date(212, 4, 2).at(15, 0, 0, 0)), morning);
}

#[test]
fn a_day_in_the_heart_of_winter_tells_of_the_frozen_canal_and_a_summer_day_of_no_frost() {
    let mut files = begun(date(212, 3, 21).at(9, 0, 0, 0));
    let summer = weather(&mut files, date(212, 7, 15).at(9, 0, 0, 0)).join(" ");
    let winter = weather(&mut files, date(213, 1, 15).at(9, 0, 0, 0)).join(" ");

    assert!(winter.contains("frozen"), "{winter}");
    assert!(
        !summer.contains("frost") && !summer.contains("frozen"),
        "{summer}"
    );
}
