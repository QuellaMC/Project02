//! A world's calendar: the person's, a whole number of weeks away, so that
//! her weekdays and her time of day are always the person's, and her dates
//! are real dates of the one calendar, each month its own length and each
//! year its leap day. Arithmetic on dates on the wall alone: no clock is
//! read here, and no time zone is known.

use jiff::Span;
use jiff::civil::{Date, DateTime};
use serde::{Deserialize, Serialize};

/// A leap year, in which every month is as long as it ever is.
const LEAP_YEAR: i16 = 2000;

/// The date a world's first day is, as its package says it: a month and a
/// day, and a year when the world counts years.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Begins {
    month: i8,
    day: i8,
    year: Option<i16>,
}

/// A world's calendar: the person's, moved a whole number of weeks, and
/// whether the world counts years.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Calendar {
    weeks: i32,
    counts_years: bool,
}

impl Begins {
    /// The date of `month`, from 1 to 12, and `day`, a day that month has
    /// in a leap year, and of `year`, from 100 to 9000, when the world
    /// counts years; none for any other.
    #[must_use]
    pub fn new(month: i8, day: i8, year: Option<i16>) -> Option<Self> {
        let longest = Date::new(LEAP_YEAR, month, 1).ok()?.days_in_month();

        ((1..=longest).contains(&day) && year.is_none_or(|year| (100..=9000).contains(&year)))
            .then_some(Self { month, day, year })
    }

    /// Its day in `year`, one of the years a calendar holds: the 29th of
    /// February in a year without one is the 28th.
    fn in_year(self, year: i16) -> Date {
        Date::new(year, self.month, self.day)
            .or_else(|_| Date::new(year, self.month, 28))
            .expect("every month has a 28th in every year a calendar holds")
    }
}

impl Calendar {
    /// The person's own calendar: no weeks away, its years counted.
    pub const THEIRS: Self = Self {
        weeks: 0,
        counts_years: true,
    };

    /// The calendar of a world that `begins` on a date, made on `today`,
    /// the person's date: the whole number of weeks that puts `today` on
    /// the date nearest to `begins`, within three days of it. With a year,
    /// that is `begins` in that year; without one, it is the `begins`
    /// nearest to `today`, before or after it.
    #[must_use]
    #[expect(
        clippy::missing_panics_doc,
        reason = "the first day of a world without a year is chosen among three years"
    )]
    pub fn begun(begins: Begins, today: Date) -> Self {
        let first = match begins.year {
            Some(year) => begins.in_year(year),
            None => [-1, 0, 1]
                .into_iter()
                .map(|years| {
                    let year = (today.year() + years).clamp(Date::MIN.year(), Date::MAX.year());

                    begins.in_year(year)
                })
                .min_by_key(|first| (*first - today).get_days().abs())
                .expect("three years to choose among"),
        };
        let days = (first - today).get_days();

        Self {
            weeks: (days + 3).div_euclid(7),
            counts_years: begins.year.is_some(),
        }
    }

    /// Whether its world counts years: she who lives in one that counts
    /// none is never told a year.
    #[must_use]
    pub fn counts_years(self) -> bool {
        self.counts_years
    }

    /// The person's date and time on the wall, `theirs`, as hers: the date
    /// moved by the calendar's weeks, the time untouched, and a date the
    /// move would put past what a calendar holds answered unmoved.
    #[must_use]
    pub fn hers(self, theirs: DateTime) -> DateTime {
        moved(theirs, i64::from(self.weeks))
    }

    /// Her date and time on the wall, `hers`, as the person's, a date the
    /// move would put past what a calendar holds answered unmoved.
    #[must_use]
    pub fn theirs(self, hers: DateTime) -> DateTime {
        moved(hers, -i64::from(self.weeks))
    }
}

/// `at` moved by `weeks`, or unmoved where that is past what a calendar
/// holds.
fn moved(at: DateTime, weeks: i64) -> DateTime {
    Span::new()
        .try_weeks(weeks)
        .and_then(|weeks| at.checked_add(weeks))
        .unwrap_or(at)
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn begins(month: i8, day: i8, year: Option<i16>) -> Begins {
        Begins::new(month, day, year).unwrap()
    }

    /// The date the calendar made from `begins` on `today` puts `today` on.
    fn first_day(begins: Begins, today: Date) -> Date {
        Calendar::begun(begins, today)
            .hers(today.at(0, 0, 0, 0))
            .date()
    }

    /// The day a calendar is made on is, in it, the date on the person's
    /// weekday nearest to the date its world begins on: in the year it says
    /// when it says one, the nearest one before or after when it says none,
    /// and the 28th of February for the 29th in a year without one.
    #[test]
    fn a_calendar_puts_the_day_it_is_made_on_the_date_nearest_to_where_its_world_begins() {
        // Made on Saturday, 7 March 2026, or on Sunday, 3 January 2027.
        for (begins, today, first) in [
            // A Saturday: that very day.
            (begins(3, 21, Some(212)), date(2026, 3, 7), date(212, 3, 21)),
            // A Thursday: the Saturday two days after it.
            (
                begins(6, 15, Some(1820)),
                date(2026, 3, 7),
                date(1820, 6, 17),
            ),
            // A Tuesday, the first day of 2030: the Saturday before it.
            (
                begins(1, 1, Some(2030)),
                date(2026, 3, 7),
                date(2029, 12, 29),
            ),
            // The 28th, a Friday: the Saturday after it.
            (
                begins(2, 29, Some(2025)),
                date(2026, 3, 7),
                date(2025, 3, 1),
            ),
            // The 30th of December before the person's date, a Wednesday:
            // the Sunday before it.
            (begins(12, 30, None), date(2027, 1, 3), date(2026, 12, 27)),
            // The 2nd of April after the person's date, a Thursday.
            (begins(4, 2, None), date(2026, 3, 7), date(2026, 4, 4)),
            // The 28th, a Saturday.
            (begins(2, 29, None), date(2026, 3, 7), date(2026, 2, 28)),
        ] {
            assert_eq!(first_day(begins, today), first, "{begins:?} on {today}");
        }
    }

    /// Hers from theirs and back: the date moves, the time does not.
    #[test]
    fn a_calendar_turns_the_persons_date_into_hers_and_back() {
        let calendar = Calendar::begun(begins(3, 21, Some(212)), date(2026, 3, 7));
        let theirs = date(2026, 11, 6).at(23, 40, 15, 0);
        let hers = calendar.hers(theirs);

        assert_eq!(hers, date(212, 11, 20).at(23, 40, 15, 0));
        assert_eq!(calendar.theirs(hers), theirs);
        assert!(calendar.counts_years());
        assert_eq!(
            Calendar::THEIRS.theirs(Calendar::THEIRS.hers(theirs)),
            theirs
        );
        assert!(!Calendar::begun(begins(4, 2, None), date(2026, 3, 7)).counts_years());
    }
}
