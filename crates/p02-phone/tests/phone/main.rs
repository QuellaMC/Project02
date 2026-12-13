//! Her phone as the daemon's other parts reach it: through the crate's
//! public API, with apps written here, the Clock and the Calendar every
//! phone comes with and Reminders, Weather, Web Search and ChatGPT, apps of
//! the App Store's catalog, a store held in memory and a clock that reads
//! one moment.
#![expect(
    clippy::unwrap_used,
    reason = "a test, and the world it builds, fail by panicking"
)]

mod ai;
mod apps;
mod calendar;
mod calls;
mod catalog;
mod chatgpt;
mod chats;
mod clock;
mod front;
mod installed;
mod net;
mod reminders;
mod rings;
mod screens;
mod search;
mod sign_in;
mod support;
mod time;
mod weather;
