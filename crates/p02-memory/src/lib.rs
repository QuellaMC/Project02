#![forbid(unsafe_code)]

mod engine;
mod extraction;
mod record;
mod store;
mod wire;

pub use engine::{Engine, EngineError, OpenEngineError, RECALL_THRESHOLD, Settings};
pub use record::{
    Hit, Memory, MemoryId, Message, ObservedOn, ParseObservedOnError, Role, Scope, Turn,
};
pub use store::{SCHEMA_VERSION, initialize};
pub use wire::{BuildClientError, Endpoint, EndpointError, OPENAI_BASE_URL};
