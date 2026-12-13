//! The time a call is given, and what a host's `time` reads from it.

use std::rc::Rc;

use jiff::ToSpan;
use jiff::civil::{DateTime, Time};
use jiff::tz::TimeZone;
use p02_core::{Calendar, Timestamp, WallClock, where_they_are};
use rquickjs::{Ctx, Exception, Object, Value};
use serde::{Deserialize, Serialize};

use crate::host::{Host, argument, named, object, to_script};

const LOCAL: &str = "time.local takes a time in whole milliseconds since the epoch and the IANA \
                     name of a time zone, both optional";
const AT: &str = "time.at takes {year, month, day, hour, minute}: a day on the calendar, an hour \
                  from 0 to 23 and a minute from 0 to 59";
const NEXT: &str = "time.next takes {hour, minute, weekdays}: an hour from 0 to 23, a minute from \
                    0 to 59 and, if it has them, weekdays, a list of days from 1 (Monday) to 7 \
                    (Sunday)";
const NO_NEXT: &str = "time.next has no such time to give";

/// The moment a call is made, the time zone the person is in and her
/// world's calendar: everything `time` answers from.
#[derive(Clone, Debug)]
pub struct Now {
    at: Timestamp,
    clock: WallClock,
}

/// A clock's reading of a moment in a zone, in her calendar, as
/// `time.local` answers it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Reading {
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AtArgument {
    year: i16,
    month: i8,
    day: i8,
    hour: i8,
    minute: i8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NextArgument {
    hour: i8,
    minute: i8,
    weekdays: Option<Vec<i8>>,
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

    /// The Unix epoch in UTC, in the person's calendar: the time of a
    /// script's first run, when it is made, before any call gives it one.
    #[must_use]
    #[expect(clippy::missing_panics_doc, reason = "the epoch is a moment")]
    pub fn epoch() -> Self {
        Self::new(
            Timestamp::from_unix_millis(0).expect("the epoch is a moment"),
            WallClock::new(TimeZone::UTC, Calendar::THEIRS),
        )
    }

    #[must_use]
    pub fn at(&self) -> &Timestamp {
        &self.at
    }

    #[must_use]
    pub fn clock(&self) -> &WallClock {
        &self.clock
    }

    fn millis(&self) -> i64 {
        self.at.unix_millis()
    }

    fn moment(&self) -> jiff::Timestamp {
        self.at.in_zone(TimeZone::UTC).timestamp()
    }
}

/// `time`: an object of `host`'s functions that read the time its call is
/// given.
///
/// # Errors
///
/// The engine's, when it cannot make it.
pub fn time<'js, H: Host>(host: &Rc<H>, ctx: &Ctx<'js>) -> rquickjs::Result<Object<'js>> {
    object(
        host,
        ctx,
        &[
            ("now", now::<H>),
            ("local", local::<H>),
            ("at", at::<H>),
            ("next", next::<H>),
        ],
    )
}

fn now<'js, H: Host>(host: &H, ctx: &Ctx<'js>, _: &[Value<'js>]) -> rquickjs::Result<Value<'js>> {
    to_script(ctx, &host.now().millis())
}

fn local<'js, H: Host>(
    host: &H,
    ctx: &Ctx<'js>,
    arguments: &[Value<'js>],
) -> rquickjs::Result<Value<'js>> {
    let takes = named::<H>(LOCAL);
    let at: Option<i64> = argument(ctx, arguments.first(), &takes)?;
    let zone: Option<String> = argument(ctx, arguments.get(1), &takes)?;
    let now = host.now();
    let at = match at {
        Some(at) => jiff::Timestamp::from_millisecond(at)
            .map_err(|_| Exception::throw_type(ctx, &takes.to_string()))?,
        None => now.moment(),
    };
    let zone = match zone {
        Some(name) => TimeZone::get(&name).map_err(|_| {
            Exception::throw_type(
                ctx,
                &format!(
                    "{}.time.local knows no time zone \"{name}\": it takes an IANA name such as \
                     \"Europe/London\"",
                    H::NAME
                ),
            )
        })?,
        None => now.clock().zone().clone(),
    };

    to_script(ctx, &reading(at, zone, now.clock().calendar()))
}

fn at<'js, H: Host>(
    host: &H,
    ctx: &Ctx<'js>,
    arguments: &[Value<'js>],
) -> rquickjs::Result<Value<'js>> {
    let takes = named::<H>(AT);
    let AtArgument {
        year,
        month,
        day,
        hour,
        minute,
    } = argument(ctx, arguments.first(), &takes)?;
    let clock = host.now().clock();
    let at = DateTime::new(year, month, day, hour, minute, 0, 0)
        .ok()
        .map(|hers| clock.calendar().theirs(hers))
        .and_then(|wanted| moment(wanted, clock.zone()))
        .ok_or_else(|| Exception::throw_type(ctx, &takes.to_string()))?;

    to_script(ctx, &at.as_millisecond())
}

fn next<'js, H: Host>(
    host: &H,
    ctx: &Ctx<'js>,
    arguments: &[Value<'js>],
) -> rquickjs::Result<Value<'js>> {
    let takes = named::<H>(NEXT);
    let NextArgument {
        hour,
        minute,
        weekdays,
    } = argument(ctx, arguments.first(), &takes)?;
    let weekdays = weekdays.unwrap_or_else(|| (1..=7).collect());
    let wanted = Time::new(hour, minute, 0, 0)
        .ok()
        .filter(|_| !weekdays.is_empty() && weekdays.iter().all(|day| (1..=7).contains(day)))
        .ok_or_else(|| Exception::throw_type(ctx, &takes.to_string()))?;
    let now = host.now();
    let next = next_moment(now.moment(), now.clock().zone(), wanted, &weekdays)
        .ok_or_else(|| Exception::throw_range(ctx, &named::<H>(NO_NEXT).to_string()))?;

    to_script(ctx, &next.as_millisecond())
}

/// `at` as a clock in `zone` reads it, in her `calendar`: the same weekday
/// and time, on her date.
fn reading(at: jiff::Timestamp, zone: TimeZone, calendar: Calendar) -> Reading {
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
fn moment(wanted: DateTime, zone: &TimeZone) -> Option<jiff::Timestamp> {
    zone.to_timestamp(wanted).ok()
}

/// The first moment after `now` at which a clock in `zone` reads `time`,
/// on a day of `weekdays` (1, Monday, to 7, Sunday), each day's as
/// [`moment`] finds it.
fn next_moment(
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
