//! Her needs as the person reads and sets them on her page, from her world
//! whether she runs or not: whether they are on, how strong each is and how
//! quickly it grows for her, in the words the person reads; and she as her
//! world's window has her, where she is and doing what, or asleep. The
//! person's switch and the speed they choose change how her body goes on
//! from now, and nothing tells her of it: she feels it.

use p02_shared::Identifier;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::world::{WorldCharacter, WorldWords};

/// Her needs as they stand now, after the person's change when they made
/// one; or why they were not read, or not changed.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(
    tag = "status",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum NeedsOutcome {
    // Boxed, since the view is many times the size of a refusal.
    Ok(Box<NeedsView>),
    /// Nothing was changed.
    Refused {
        reason: NeedsRefusal,
        message: String,
    },
    /// Her world could not be read or written: it is as it was.
    Failed {
        message: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum NeedsRefusal {
    UnknownCharacter,
    /// Her package says nothing of needs, she lives in no world here, her
    /// settings do not run it, or she is switched off.
    NoNeeds,
    /// She has no need of that id.
    UnknownNeed,
    /// No speed has that id.
    UnknownSpeed,
}

/// Her needs as the person reads them: whether they are on; she, as her
/// world's window has her, and the name of the place she is in; each need
/// she has, the hunger and tiredness every character with needs has and
/// then her own; and the steps a need's strength reads as and the speeds it
/// can grow at, each in order, from the weakest and the slowest.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
pub struct NeedsView {
    pub on: bool,
    pub her: WorldCharacter,
    pub r#where: WorldWords,
    pub needs: Vec<Need>,
    pub steps: Vec<NeedStep>,
    pub speeds: Vec<NeedSpeed>,
}

/// A need of hers as it stands: its id, its name and how it grows, which
/// the person reads, the icon and the tint it is drawn with, names of the
/// page's own set, its strength, a whole number from 0, nothing, to 100, as
/// strong as it gets, the id of the step that is, and the id of the speed
/// it grows at for her.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
pub struct Need {
    pub id: Identifier,
    pub name: String,
    pub grows: String,
    pub icon: String,
    pub tint: String,
    pub strength: u32,
    pub step: Identifier,
    pub speed: Identifier,
}

/// How strong a need is, in words: its id, the name a person reads, and the
/// strength it begins at, from 0 to 100.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
pub struct NeedStep {
    pub id: Identifier,
    pub name: String,
    pub from: u32,
}

/// How quickly a need grows for her, in words: its id, and the name a
/// person reads.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
pub struct NeedSpeed {
    pub id: Identifier,
    pub name: String,
}

/// The person's switch for her needs: on, they grow and are eased; off,
/// they stand still where they are.
#[derive(Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct SwitchNeedsBody {
    pub on: bool,
}

/// The speed the person chooses for one of her needs, by its id.
#[derive(Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct SetNeedSpeedBody {
    pub speed: String,
}
