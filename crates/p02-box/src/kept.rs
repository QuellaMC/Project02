use p02_core::Timestamp;
use p02_shared::{BoundJsonError, Credentials, JsonLimits, bound_json};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

pub trait Ring: Serialize + DeserializeOwned {
    fn id(&self) -> &str;

    fn at(&self) -> &Timestamp;
}

#[derive(Clone, Debug, PartialEq)]
pub struct Kept<R> {
    pub storage: Map<String, Value>,
    rings: Vec<R>,
}

impl<R> Default for Kept<R> {
    fn default() -> Self {
        Self {
            storage: Map::new(),
            rings: Vec::new(),
        }
    }
}

impl<R: Ring> Kept<R> {
    #[must_use]
    pub fn of(document: &Value) -> Self {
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
            if let Ok(ring) = R::deserialize(ring) {
                kept.set_ring(ring);
            }
        }

        kept
    }

    #[must_use]
    pub fn document(&self) -> Value {
        json!({"storage": self.storage, "rings": self.rings})
    }

    pub fn fits(&self, name: &str) -> Result<(), BoundJsonError> {
        bound_json(
            self.document(),
            name,
            JsonLimits::default(),
            Credentials::Keep,
        )
        .map(drop)
    }

    #[must_use]
    pub fn rings(&self) -> &[R] {
        &self.rings
    }

    pub fn set_ring(&mut self, ring: R) {
        self.cancel_ring(ring.id());

        let place = self.rings.partition_point(|kept| key(kept) <= key(&ring));

        self.rings.insert(place, ring);
    }

    pub fn cancel_ring(&mut self, id: &str) {
        self.rings.retain(|kept| kept.id() != id);
    }

    #[must_use]
    pub fn holds(&self, ring: &R) -> bool {
        self.rings.iter().any(|kept| key(kept) == key(ring))
    }

    pub fn let_go(&mut self, ring: &R) {
        self.rings.retain(|kept| key(kept) != key(ring));
    }
}

fn key<R: Ring>(ring: &R) -> (&Timestamp, &str) {
    (ring.at(), ring.id())
}
