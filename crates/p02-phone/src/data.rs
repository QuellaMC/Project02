use std::ops::{Deref, DerefMut};

use p02_contracts::{LeasedFiles, StoreError};
use p02_core::Timestamp;
use p02_shared::{BoundJsonError, Identifier};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Kept(p02_box::Kept<Ring>);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ring {
    id: String,
    at: Timestamp,
    title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    body: Option<String>,
}

impl Ring {
    pub(crate) fn new(id: String, at: Timestamp, title: String, body: Option<String>) -> Self {
        Self {
            id,
            at,
            title,
            body,
        }
    }

    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    #[must_use]
    pub fn at(&self) -> &Timestamp {
        &self.at
    }

    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    #[must_use]
    pub fn body(&self) -> Option<&str> {
        self.body.as_deref()
    }

    pub(crate) fn shown(&self) -> Value {
        let mut shown = json!({
            "id": self.id,
            "at": self.at.unix_millis(),
            "title": self.title,
        });

        if let Some(body) = &self.body {
            shown["body"] = json!(body);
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
    pub(crate) fn read(files: &dyn LeasedFiles, app: &Identifier) -> Result<Self, StoreError> {
        let kept = files
            .read_json(&path(app))?
            .map(|document| p02_box::Kept::of(&document));

        Ok(Self(kept.unwrap_or_default()))
    }

    pub(crate) fn write(
        &self,
        files: &mut dyn LeasedFiles,
        app: &Identifier,
    ) -> Result<(), StoreError> {
        files.write_json(&path(app), &self.document())
    }

    pub(crate) fn remove(files: &mut dyn LeasedFiles, app: &Identifier) -> Result<(), StoreError> {
        files.remove(&path(app))
    }

    pub(crate) fn fits(&self) -> Result<(), BoundJsonError> {
        self.0.fits("phone")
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

fn path(app: &Identifier) -> String {
    format!("apps/{app}.json")
}
