//! The time a call into the phone is given, and what `phone.time` reads
//! from it.

use jiff::ToSpan;
use jiff::civil::{DateTime, Time};
use jiff::tz::TimeZone;
use p02_core::{Calendar, Timestamp, WallClock, where_they_are};
use serde::Serialize;

/// The moment a call into the phone is made, the time zone the person is
/// in and her world's calendar: everything `phone.time` answers from.
#[derive(Clone, Debug)]
pub struct Now {
    at: Timestamp,
    clock: WallClock,
}

/// A clock's reading of a moment in a zone, in her calendar, as
/// `phone.time.local` answers it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Reading {
    year: i16,
    /// Whether her world counts its years, so that she tells one.
    counts_years: bool,
    /// 1 to 12.
    month: i8,
    day: i8,
    hour: i8,
    minute: i8,
    second: i8,
    /// 1, Monday, to 7, Sunday.
    weekday: i8,
    /// The zone's IANA name, or `null` for a zone that has none.
    zone: Option<String>,
    offset_minutes: i32,
}

impl Now {
    #[must_use]
    pub fn new(at: Timestamp, clock: WallClock) -> Self {
        Self { at, clock }
    }

    /// The moment it is by the system clock, where the machine's time zone
    /// says the person is, in her `calendar`.
    #[must_use]
    pub fn system(calendar: Calendar) -> Self {
        Self::new(Timestamp::now(), WallClock::new(where_they_are(), calendar))
    }

    /// The Unix epoch in UTC, in the person's calendar: the time of an app's
    /// first run, when it is made, before any call gives it one.
    pub(crate) fn epoch() -> Self {
        Self::new(
            Timestamp::from_unix_millis(0).expect("the epoch is a moment"),
            WallClock::new(TimeZone::UTC, Calendar::THEIRS),
        )
    }

    pub(crate) fn at(&self) -> &Timestamp {
        &self.at
    }

    pub(crate) fn millis(&self) -> i64 {
        self.at.unix_millis()
    }

    pub(crate) fn moment(&self) -> jiff::Timestamp {
        self.at.in_zone(TimeZone::UTC).timestamp()
    }

    pub(crate) fn clock(&self) -> &WallClock {
        &self.clock
    }
}

/// `at` as a clock in `zone` reads it, in her `calendar`: the same weekday
/// and time, on her date.
pub(crate) fn reading(at: jiff::Timestamp, zone: TimeZone, calendar: Calendar) -> Reading {
    let clock = at.to_zoned(zone);
    let hers = calendar.hers(clock.datetime());

    Reading {
        year: hers.year(),
        counts_years: calendar.counts_years(),
        month: hers.month(),
        day: hers.day(),
        hour: hers.hour(),
        minute: hers.minute(),
        second: hers.second(),
        weekday: hers.weekday().to_monday_one_offset(),
        zone: clock.time_zone().iana_name().map(str::to_owned),
        offset_minutes: clock.offset().seconds() / 60,
    }
}

/// The moment at which a clock in `zone` reads `wanted`. A time the clocks
/// skip comes as much later as they jumped, and one they pass twice comes
/// the first time, as jiff resolves them; none past the moments jiff keeps.
pub(crate) fn moment(wanted: DateTime, zone: &TimeZone) -> Option<jiff::Timestamp> {
    zone.to_timestamp(wanted).ok()
}

/// The first moment after `now` at which a clock in `zone` reads `time`,
/// on a day of `weekdays` (1, Monday, to 7, Sunday), each day's as
/// [`moment`] finds it.
pub(crate) fn next(
    now: jiff::Timestamp,
    zone: &TimeZone,
    time: Time,
    weekdays: &[i8],
) -> Option<jiff::Timestamp> {
    let today = now.to_zoned(zone.clone()).date();

    (0..=7).find_map(|days| {
        let day = today.checked_add(days.days()).ok()?;

        if !weekdays.contains(&day.weekday().to_monday_one_offset()) {
            return None;
        }

        moment(day.to_datetime(time), zone).filter(|moment| *moment > now)
    })
}
