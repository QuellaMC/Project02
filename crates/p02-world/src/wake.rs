use p02_contracts::{LeasedFiles, StoreError};
use p02_core::Timestamp;
use p02_shared::Identifier;

use crate::added::Plugins;
use crate::definition::WorldDefinition;
use crate::kept::Kept;

/// A wake runs no ring: its ring runs at the next read of her world.
///
/// # Errors
///
/// The store's, when it fails.
pub fn next_wake(
    files: &dyn LeasedFiles,
    package: Option<&WorldDefinition>,
    her: &Identifier,
) -> Result<Option<Timestamp>, StoreError> {
    let (plugins, _) = Plugins::read(files, package)?;
    let mut next = None;

    for plugin in plugins.all {
        if !plugin.wakes() {
            continue;
        }

        let soonest = Kept::read(files, plugin.id())?.and_then(|kept| {
            kept.rings()
                .iter()
                .find(|ring| ring.is_for(her))
                .map(|ring| ring.at().clone())
        });

        next = next.into_iter().chain(soonest).min();
    }

    Ok(next)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Arc;

    use serde_json::{Value, json};

    use super::*;
    use crate::kept::Ring;
    use crate::plugin::Plugin;

    /// A world's files in memory, its documents alone.
    #[derive(Debug, Default)]
    struct Files(BTreeMap<String, Value>);

    impl LeasedFiles for Files {
        fn read_json(&self, path: &str) -> Result<Option<Value>, StoreError> {
            Ok(self.0.get(path).cloned())
        }

        fn read_jsonl(&self, _: &str) -> Result<Vec<Value>, StoreError> {
            unreachable!("what wakes her is kept in documents")
        }

        fn count_jsonl(&self, _: &str) -> Result<u64, StoreError> {
            unreachable!("what wakes her is kept in documents")
        }

        fn read_text(&self, _: &str) -> Result<Option<String>, StoreError> {
            unreachable!("what wakes her is kept in documents")
        }

        fn write_json(&mut self, path: &str, value: &Value) -> Result<(), StoreError> {
            self.0.insert(path.to_owned(), value.clone());
            Ok(())
        }

        fn append_jsonl(&mut self, _: &str, _: &Value) -> Result<(), StoreError> {
            unreachable!("what wakes her is kept in documents")
        }

        fn write_text(&mut self, _: &str, _: &str) -> Result<(), StoreError> {
            unreachable!("what wakes her is kept in documents")
        }

        fn remove(&mut self, _: &str) -> Result<(), StoreError> {
            unreachable!("what wakes her is never removed")
        }
    }

    fn id(text: &str) -> Identifier {
        Identifier::new(text).unwrap()
    }

    fn at(moment: &str) -> Timestamp {
        Timestamp::new(moment).unwrap()
    }

    /// A plugin of id `id` whose manifest says it wakes her.
    fn waking(id: &str) -> Arc<Plugin> {
        Plugin::made(&format!(
            "export const manifest = {{format: 'project02.world-plugin.v1', id: '{id}', name: \
             'The {id}', summary: 'A plugin.', version: '1.0.0', icon: 'cloud', tint: 'blue', \
             wakes: true}};"
        ))
        .unwrap()
    }

    /// The yard, whose bell and barge both wake whom their rings are for.
    fn yard() -> WorldDefinition {
        WorldDefinition::from_value(&json!({
            "id": "the-yard",
            "name": "The Yard",
            "places": [{"id": "kitchen", "name": "The Kitchen"}],
        }))
        .unwrap()
        .with_plugins(vec![waking("bell"), waking("barge")])
    }

    /// Keeps `rings` for the plugin of id `plugin`: each its id, when it
    /// comes due, and whom it is for, none for everyone living there.
    fn keep(files: &mut Files, plugin: &str, rings: &[(&str, &str, Option<&str>)]) {
        let mut kept = Kept::default();

        for (ring, moment, her) in rings {
            kept.set_ring(Ring::new((*ring).to_owned(), at(moment), her.map(id)));
        }

        kept.write(files, &id(plugin)).unwrap();
    }

    /// No client can see when her actor is to wake: the soonest ring for
    /// her or for everyone living there, never one for another. The bell
    /// rings for Juno at eight and for Mira at eleven, the barge for
    /// everyone at ten.
    #[test]
    fn her_next_wake_is_the_soonest_ring_for_her_or_for_everyone_never_for_another() {
        let yard = yard();
        let mut files = Files::default();
        let next = |files: &Files, her: &str| next_wake(files, Some(&yard), &id(her)).unwrap();

        keep(
            &mut files,
            "bell",
            &[
                ("juno", "2026-12-01T08:00:00.000Z", Some("juno")),
                ("mira", "2026-12-01T11:00:00.000Z", Some("mira")),
            ],
        );
        keep(
            &mut files,
            "barge",
            &[("supplies", "2026-12-01T10:00:00.000Z", None)],
        );

        assert_eq!(next(&files, "mira"), Some(at("2026-12-01T10:00:00.000Z")));
        assert_eq!(next(&files, "juno"), Some(at("2026-12-01T08:00:00.000Z")));
        assert_eq!(next(&files, "nell"), Some(at("2026-12-01T10:00:00.000Z")));

        keep(&mut files, "barge", &[]);

        assert_eq!(next(&files, "mira"), Some(at("2026-12-01T11:00:00.000Z")));
        assert_eq!(next(&files, "nell"), None);
    }
}
