//! What a world's plugin keeps, in one file among the living world's files:
//! `plugins/<plugin id>.json`, holding `{"storage": {...}, "rings":
//! [...]}`. A plugin has begun in a world once its file is there.

use p02_contracts::{LeasedFiles, StoreError};
use p02_core::Timestamp;
use p02_shared::{BoundJsonError, Credentials, Identifier, JsonLimits, bound_json};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// The most rings a plugin holds.
pub(crate) const MOST_RINGS: usize = 64;

/// What a plugin keeps: its storage, a JSON value under each key, and its
/// rings, soonest first.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Kept {
    pub(crate) storage: Map<String, Value>,
    rings: Vec<Ring>,
}

/// A time of a plugin's own: its id, the plugin's own name for it, the
/// moment it comes due, and the character living there it is for, by her
/// id; none, it is for everyone living there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Ring {
    id: String,
    at: Timestamp,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    her: Option<Identifier>,
}

impl Ring {
    pub(crate) fn new(id: String, at: Timestamp, her: Option<Identifier>) -> Self {
        Self { id, at, her }
    }

    pub(crate) fn at(&self) -> &Timestamp {
        &self.at
    }

    /// Whether it is for `her`: set for her, or for everyone living there.
    pub(crate) fn is_for(&self, her: &Identifier) -> bool {
        self.her.as_ref().is_none_or(|for_whom| for_whom == her)
    }

    /// The ring as a script meets it: `at` in milliseconds since the epoch.
    pub(crate) fn shown(&self) -> Value {
        let mut shown = json!({"id": self.id, "at": self.at.unix_millis()});

        if let Some(her) = &self.her {
            shown["her"] = json!(her);
        }

        shown
    }

    /// Whether `other` is this ring, still set for the same time.
    fn is(&self, other: &Self) -> bool {
        self.id == other.id && self.at == other.at
    }
}

impl Kept {
    /// What `plugin` keeps, read forgivingly: none when it has no file, as
    /// a plugin that has not begun has none; a member that does not read
    /// is empty, and a ring that does not read is passed over.
    pub(crate) fn read(
        files: &dyn LeasedFiles,
        plugin: &Identifier,
    ) -> Result<Option<Self>, StoreError> {
        let Some(document) = files.read_json(&path(plugin))? else {
            return Ok(None);
        };
        let mut kept = Self {
            storage: document
                .get("storage")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
            rings: Vec::new(),
        };

        for ring in document
            .get("rings")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if let Ok(ring) = Ring::deserialize(ring) {
                kept.place(ring);
            }
        }

        Ok(Some(kept))
    }

    /// Replaces what `plugin`'s file holds with this, whole.
    pub(crate) fn write(
        &self,
        files: &mut dyn LeasedFiles,
        plugin: &Identifier,
    ) -> Result<(), StoreError> {
        files.write_json(&path(plugin), &self.document())
    }

    /// Removes `plugin`'s file, and with it all it keeps and its rings.
    pub(crate) fn remove(
        files: &mut dyn LeasedFiles,
        plugin: &Identifier,
    ) -> Result<(), StoreError> {
        files.remove(&path(plugin))
    }

    /// Whether this keeps within the JSON limits the store holds a file
    /// to; a value past them is named from `world`, as the script names
    /// what it keeps.
    pub(crate) fn fits(&self) -> Result<(), BoundJsonError> {
        bound_json(
            self.document(),
            "world",
            JsonLimits::default(),
            Credentials::Keep,
        )
        .map(drop)
    }

    pub(crate) fn rings(&self) -> &[Ring] {
        &self.rings
    }

    /// Sets `ring`, in place of the ring of its id if there is one: whether
    /// it is set, which it is not when no ring has its id and the plugin
    /// holds the most it can.
    pub(crate) fn set_ring(&mut self, ring: Ring) -> bool {
        let held = self.rings.iter().any(|kept| kept.id == ring.id);

        if !held && self.rings.len() >= MOST_RINGS {
            return false;
        }

        self.place(ring);
        true
    }

    pub(crate) fn cancel_ring(&mut self, id: &str) {
        self.rings.retain(|kept| kept.id != id);
    }

    /// The soonest of its rings, when it is due at `now`: set for `now` or
    /// before.
    pub(crate) fn due(&self, now: &Timestamp) -> Option<&Ring> {
        self.rings.first().filter(|ring| ring.at <= *now)
    }

    /// Lets `ring` go, unless it was set anew for another time.
    pub(crate) fn let_go(&mut self, ring: &Ring) {
        self.rings.retain(|kept| !kept.is(ring));
    }

    /// Puts `ring` among the rings in their order, in place of the ring of
    /// its id if there is one.
    fn place(&mut self, ring: Ring) {
        self.rings.retain(|kept| kept.id != ring.id);

        let place = self
            .rings
            .partition_point(|kept| (&kept.at, &kept.id) <= (&ring.at, &ring.id));

        self.rings.insert(place, ring);
    }

    fn document(&self) -> Value {
        json!({"storage": self.storage, "rings": self.rings})
    }
}

fn path(plugin: &Identifier) -> String {
    format!("plugins/{plugin}.json")
}
