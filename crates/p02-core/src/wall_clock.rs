//! A moment as she is told it: the date and the time on the person's wall,
//! where the machine's time zone says they are, in the calendar she lives
//! by. The machine's zone is read here alone.

use jiff::civil::DateTime;
use jiff::tz::TimeZone;

use crate::calendar::Calendar;
use crate::event::Timestamp;

/// What turns a moment into the date and the time she is told: the zone
/// the person is in, and the calendar she lives by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WallClock {
    zone: TimeZone,
    calendar: Calendar,
}

/// A moment as she is told it: her date and time on the wall, and the year
/// she is told, none where her world counts none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Told {
    pub wall: DateTime,
    pub year: Option<i16>,
}

/// Where the person is: the machine's time zone, which no setting could
/// know better and which is read from the machine's files; a zone that
/// cannot be read is taken as UTC.
#[must_use]
pub fn where_they_are() -> TimeZone {
    TimeZone::system()
}

impl WallClock {
    #[must_use]
    pub fn new(zone: TimeZone, calendar: Calendar) -> Self {
        Self { zone, calendar }
    }

    #[must_use]
    pub fn zone(&self) -> &TimeZone {
        &self.zone
    }

    #[must_use]
    pub fn calendar(&self) -> Calendar {
        self.calendar
    }

    /// `moment` as she is told it.
    #[must_use]
    pub fn told(&self, moment: &Timestamp) -> Told {
        let wall = self
            .calendar
            .hers(moment.in_zone(self.zone.clone()).datetime());

        Told {
            wall,
            year: self.calendar.counts_years().then_some(wall.year()),
        }
    }
}
