#![forbid(unsafe_code)]

mod body;
mod definition;
mod kind;
mod living;
mod need;

pub use body::{Doing, NeedNow, NeedsNow, Resident, Sleep};
pub use definition::{WorldDefinition, WorldDefinitionError};
pub use kind::Kind;
pub use living::{
    Deed, Enough, Entry, Hand, Here, LeaveError, Leaving, LivingWorld, Made, Named, NeedsError,
    Place, RemoveError, Thing, TimesError, Used, View, WorldError, Written,
};
pub use need::{FULL, NeedsDefinition, NeedsDefinitionError, Speed, Step};

/// The plugin a character lives in her world through: her package switches
/// it on when it brings a world, and it runs for no character whose package
/// brings none.
pub const WORLD_PLUGIN: &str = "world";
