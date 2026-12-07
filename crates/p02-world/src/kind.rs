//! The kinds of thing, one list: each with the name a person reads it by,
//! the icon and the tint a thing of it is kept with, names of the page's
//! own set, what using a thing of it does to her hunger, and whether a
//! thing of it runs out.

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::need::FULL;

/// The page's plainest icon and tint, which it draws whatever it does not
/// know with: a place she finds, and a thing of no kind of its own.
pub(crate) const PLAIN_ICON: &str = "grid";
pub(crate) const PLAIN_TINT: &str = "gray";

/// How far a drink brings her hunger down.
const A_DRINK: u32 = 25_000;

/// What kind of thing a thing is: she says it of what she makes, and the
/// person of what they leave her. A thing keeps it by its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kind {
    name: &'static str,
    display_name: &'static str,
    icon: &'static str,
    tint: &'static str,
    sates: u32,
    runs_out: bool,
}

impl Kind {
    /// Every kind, `other` last.
    pub const ALL: [Self; 8] = [
        Self::new("gift", "Gift", "gift", "pink", 0, false),
        Self::new("food", "Food", "fork", "orange", FULL, true),
        Self::new("drink", "Drink", "cup", "brown", A_DRINK, true),
        Self::new("flower", "Flower", "flower", "mint", 0, false),
        Self::new("book", "Book", "book", "indigo", 0, false),
        Self::new("clothing", "Clothing", "shirt", "blue", 0, false),
        Self::new("letter", "Letter", "envelope", "teal", 0, false),
        Self::OTHER,
    ];

    /// The kind of a thing given none.
    pub const OTHER: Self = Self::new("other", "Other", PLAIN_ICON, PLAIN_TINT, 0, false);

    const fn new(
        name: &'static str,
        display_name: &'static str,
        icon: &'static str,
        tint: &'static str,
        sates: u32,
        runs_out: bool,
    ) -> Self {
        Self {
            name,
            display_name,
            icon,
            tint,
            sates,
            runs_out,
        }
    }

    /// The kind called `name`, none when no kind is.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name == name)
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        self.name
    }

    /// The name a person reads it by.
    #[must_use]
    pub fn display_name(self) -> &'static str {
        self.display_name
    }

    #[must_use]
    pub fn icon(self) -> &'static str {
        self.icon
    }

    #[must_use]
    pub fn tint(self) -> &'static str {
        self.tint
    }

    /// How far using a thing of it brings her hunger down: food takes it
    /// to nothing, a drink some of the way, anything else not at all.
    pub(crate) fn sates(self) -> u32 {
        self.sates
    }

    /// Whether a thing of it runs out: food and drink are enough for a
    /// number of times, and gone once used that many.
    #[must_use]
    pub fn runs_out(self) -> bool {
        self.runs_out
    }
}

/// A thing kept before kinds were kept is of kind `other`.
impl Default for Kind {
    fn default() -> Self {
        Self::OTHER
    }
}

impl Serialize for Kind {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name)
    }
}

impl<'de> Deserialize<'de> for Kind {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;

        Self::named(&name)
            .ok_or_else(|| D::Error::custom(format!("there is no kind of thing \"{name}\"")))
    }
}
