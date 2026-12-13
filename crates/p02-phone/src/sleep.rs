//! Her sleep times as her package gives them, which her Clock takes as its
//! own once, when it keeps none: from then on they are hers.

use jiff::civil::Time;
use p02_contracts::LeasedFiles;
use p02_core::SleepTimes;
use serde_json::{Map, Value, json};

use crate::data::Kept;
use crate::error::PhoneError;
use crate::phone::{Phone, action_of};
use crate::time::Now;

/// The Clock every phone comes with.
const CLOCK: &str = "clock";
/// Where the Clock keeps her sleep times.
const KEPT: &str = "sleep";
/// The Clock's action she sets her sleep times with.
const SET: &str = "set_sleep_times";

impl Phone {
    /// Her Clock takes `sleep`, the times her package gives her, as its own
    /// when it keeps none, by the action she sets them with, at `now`: as
    /// nobody's deed, so what she has in front and what she last did stay
    /// as they were. Times it keeps are hers, and stay.
    ///
    /// # Errors
    ///
    /// [`PhoneError`] when the Clock fails to take them or the store fails.
    pub fn take_sleep(
        &self,
        files: &mut dyn LeasedFiles,
        sleep: &SleepTimes,
        now: &Now,
    ) -> Result<(), PhoneError> {
        let Some(clock) = self.compiled(CLOCK) else {
            return Ok(());
        };

        if Kept::read(files, clock.id())?.storage.contains_key(KEPT) {
            return Ok(());
        }

        let input = Map::from_iter([
            ("windDown".to_owned(), time(sleep.wind_down)),
            ("wakeUp".to_owned(), time(sleep.wake_up)),
        ]);

        self.take(files, clock, action_of(clock, SET)?, &input, &[], now)
            .map(drop)
    }
}

/// A time of day as the Clock's actions take one.
fn time(of_day: Time) -> Value {
    json!({"hour": of_day.hour(), "minute": of_day.minute()})
}
