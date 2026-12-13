#![forbid(unsafe_code)]

mod body;
mod calendar;
mod definition;
mod kind;
mod living;
mod need;
mod plugin;

pub use body::{Doing, NeedNow, NeedsNow, Resident, Sleep};
pub use calendar::calendar;
pub use definition::{WorldDefinition, WorldDefinitionError, lowercase_id};
pub use kind::Kind;
pub use living::{
    Deed, Enough, Entry, Hand, Here, LeaveError, Leaving, LivingWorld, Made, Named, NeedsError,
    Place, RemoveError, Thing, TimesError, Used, View, WorldError, Written,
};
pub use need::{FULL, NeedsDefinition, NeedsDefinitionError, Speed, Step};
pub use p02_box::Now;
pub use plugin::{MAX_PLUGIN_BYTES, Plugin, it_may};

/// The plugin a character lives in her world through: her package switches
/// it on when it names a world, and it runs for no character whose world is
/// not here.
pub const WORLD_PLUGIN: &str = "world";
