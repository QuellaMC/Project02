//! The apps every phone comes with, compiled into the daemon from `apps/`.

use std::sync::LazyLock;

use crate::app::App;
use crate::phone::Phone;

/// Each app every phone comes with, by its file's name in `apps/`, and the
/// text of that file.
const BUNDLED: [(&str, &str); 2] = [
    ("clock.js", include_str!("../apps/clock.js")),
    ("calendar.js", include_str!("../apps/calendar.js")),
];

static BUNDLED_PHONE: LazyLock<Phone> = LazyLock::new(|| {
    Phone::new(
        BUNDLED
            .iter()
            .map(|&(file, text)| {
                App::new(text).unwrap_or_else(|error| {
                    panic!("the bundled app in apps/{file} is refused: {error}")
                })
            })
            .collect(),
    )
});

impl Phone {
    /// The phone every character has: it comes with the apps compiled into
    /// the daemon, made once, and what is installed on it is hers, in the
    /// files each call is given.
    #[must_use]
    pub fn bundled() -> &'static Self {
        &BUNDLED_PHONE
    }
}
