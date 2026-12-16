use std::ops::{Deref, DerefMut};

use p02_contracts::{LeasedFiles, StoreError};
use p02_core::Timestamp;
use p02_shared::{BoundJsonError, Identifier};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub(crate) const MOST_RINGS: usize = 64;

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Kept(p02_box::Kept<Ring>);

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

    pub(crate) fn is_for(&self, her: &Identifier) -> bool {
        self.her.as_ref().is_none_or(|for_whom| for_whom == her)
    }

    pub(crate) fn shown(&self) -> Value {
        let mut shown = json!({"id": self.id, "at": self.at.unix_millis()});

        if let Some(her) = &self.her {
            shown["her"] = json!(her);
        }

        shown
    }
}

impl p02_box::Ring for Ring {
    fn id(&self) -> &str {
        &self.id
    }

    fn at(&self) -> &Timestamp {
        &self.at
    }
}

impl Kept {
    pub(crate) fn read(
        files: &dyn LeasedFiles,
        plugin: &Identifier,
    ) -> Result<Option<Self>, StoreError> {
        let kept = files
            .read_json(&path(plugin))?
            .map(|document| p02_box::Kept::of(&document));

        Ok(kept.map(Self))
    }

    pub(crate) fn write(
        &self,
        files: &mut dyn LeasedFiles,
        plugin: &Identifier,
    ) -> Result<(), StoreError> {
        files.write_json(&path(plugin), &self.document())
    }

    pub(crate) fn remove(
        files: &mut dyn LeasedFiles,
        plugin: &Identifier,
    ) -> Result<(), StoreError> {
        files.remove(&path(plugin))
    }

    pub(crate) fn fits(&self) -> Result<(), BoundJsonError> {
        self.0.fits("world")
    }

    pub(crate) fn set_ring(&mut self, ring: Ring) -> bool {
        let held = self.rings().iter().any(|kept| kept.id == ring.id);

        if !held && self.rings().len() >= MOST_RINGS {
            return false;
        }

        self.0.set_ring(ring);
        true
    }

    pub(crate) fn due(&self, now: &Timestamp) -> Option<&Ring> {
        self.rings().first().filter(|ring| ring.at <= *now)
    }
}

impl Deref for Kept {
    type Target = p02_box::Kept<Ring>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for Kept {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

fn path(plugin: &Identifier) -> String {
    format!("plugins/{plugin}.json")
}
