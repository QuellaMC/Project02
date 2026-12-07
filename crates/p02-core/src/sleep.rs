use jiff::civil::Time;

/// When she winds down for bed and when she gets up, each a time of her
/// day, as her package gives them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SleepTimes {
    pub wind_down: Time,
    pub wake_up: Time,
}

/// The time of day `text` says as a package writes one, `HH:MM` on a
/// 24-hour clock, such as `07:00`; none when it says none.
#[must_use]
pub fn time_of_day(text: &str) -> Option<Time> {
    let (hour, minute) = text.split_once(':')?;
    let two_digits = |digits: &str| {
        (digits.len() == 2 && digits.bytes().all(|byte| byte.is_ascii_digit()))
            .then(|| digits.parse().ok())
            .flatten()
    };

    Time::new(two_digits(hour)?, two_digits(minute)?, 0, 0).ok()
}
