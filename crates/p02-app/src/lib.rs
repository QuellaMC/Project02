#![forbid(unsafe_code)]

mod apps;
mod character;
mod chatgpt;
mod chats;
mod config_control;
mod confirmation;
mod connections;
mod daemon;
mod history;
mod keeper;
mod outcome;
mod packages;
mod pairing;
mod phone;
mod reconcile;
mod rings;
mod translator;
mod world;

pub use chatgpt::kept_sign_in;
pub use chats::Message;
pub use daemon::{Daemon, DaemonSettings, Durations, OpenDaemonError, Plugin, Presence};
pub use history::HistoryPage;
pub use outcome::package_report;
