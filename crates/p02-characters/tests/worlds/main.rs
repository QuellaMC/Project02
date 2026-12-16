#![expect(
    clippy::unwrap_used,
    reason = "a test, and the world it builds, fail by panicking"
)]

mod barge;
mod fishing;
mod support;
mod weather;
