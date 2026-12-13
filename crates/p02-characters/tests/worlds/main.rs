//! The worlds the app comes with, as the daemon's other parts reach them:
//! Sevenlock's plugins, Weather, The Barge and Fishing, each running in its
//! living world through the world's own calls, its files held in memory and
//! its moments those of her calendar, wherever the machine's clock is.
#![expect(
    clippy::unwrap_used,
    reason = "a test, and the world it builds, fail by panicking"
)]

mod barge;
mod fishing;
mod support;
mod weather;
