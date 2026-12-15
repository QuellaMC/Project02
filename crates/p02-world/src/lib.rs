#![forbid(unsafe_code)]

mod added;
mod body;
mod calendar;
mod definition;
mod host;
mod kept;
mod kind;
mod living;
mod lore;
mod need;
mod plugin;
mod wake;

pub use added::{WorldPluginError, add_plugin, preview_plugin, remove_plugin};
pub use body::{Doing, NeedNow, NeedsNow, Resident, Sleep};
pub use calendar::calendar;
pub use definition::{WorldDefinition, WorldDefinitionError, lowercase_id};
pub use kind::Kind;
pub use living::{
    Deed, Enough, Entry, Hand, Here, LeaveError, Leaving, LivingWorld, MOST_TIMES, Made, Named,
    NeedsError, Place, PluginView, RemoveError, RemovePlaceError, Thing, TimesError, Used, View,
    WorldError, Written,
};
pub use lore::{Passage, PassageError, brought_to_mind};
pub use need::{FULL, NeedsDefinition, NeedsDefinitionError, Speed, Step};
pub use plugin::{MAX_PLUGIN_BYTES, Plugin, it_may};
pub use wake::{let_wake, next_wake};

/// The plugin a character lives in her world through: her package switches
/// it on when it names a world, and it runs for no character whose world is
/// not here.
pub const WORLD_PLUGIN: &str = "world";
