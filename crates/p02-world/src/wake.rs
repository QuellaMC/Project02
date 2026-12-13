//! Whether a plugin of her world wakes her, and when one next does. A
//! plugin whose manifest says it wakes her does unless the person said it
//! may not, as `plugins.json` keeps what they said, at each of its rings
//! for her or for everyone living there. Its rings ring when her world is
//! read whether it may or not.

use p02_contracts::{LeasedFiles, StoreError};
use p02_core::Timestamp;
use p02_shared::Identifier;

use crate::added::{Plugins, Said, WorldPluginError};
use crate::definition::WorldDefinition;
use crate::kept::Kept;

/// When a plugin of her world next wakes `her`, as `files`, the world's,
/// keep it: the soonest ring for her or for everyone living there, of its
/// plugins, `package` being its package while it is at hand, whose
/// manifests say they wake her and that the person did not say may not;
/// none when there is none. Read without running any ring.
///
/// # Errors
///
/// The store's, when it fails.
pub fn next_wake(
    files: &dyn LeasedFiles,
    package: Option<&WorldDefinition>,
    her: &Identifier,
) -> Result<Option<Timestamp>, StoreError> {
    let said = Said::read(files)?;
    let (plugins, _) = Plugins::read(files, package)?;
    let mut next = None;

    for plugin in plugins.all {
        if !plugin.wakes() || said.quiets(her, plugin.id()) {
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

/// Lets the plugin of id `plugin` of her world wake `her`, or not, as the
/// person says, in `files`, the world's, `package` being its package while
/// it is at hand: their say is kept with her world. While it may not, its
/// rings still ring when her world is read, and none of them wakes her.
///
/// # Errors
///
/// [`WorldPluginError::NoPlugin`] for a plugin her world does not have,
/// [`WorldPluginError::CannotWake`] for one that does not say it wakes her,
/// or the store's.
pub fn let_wake(
    files: &mut dyn LeasedFiles,
    package: Option<&WorldDefinition>,
    her: &Identifier,
    plugin: &str,
    allowed: bool,
) -> Result<(), WorldPluginError> {
    let (plugins, _) = Plugins::read(files, package)?;
    let plugin = plugins
        .all
        .iter()
        .find(|held| held.id().as_str() == plugin)
        .ok_or_else(|| WorldPluginError::NoPlugin(plugin.to_owned()))?;

    if !plugin.wakes() {
        return Err(WorldPluginError::CannotWake(plugin.name().to_owned()));
    }

    let mut said = Said::read(files)?;
    let mut quiet = said.quiet.remove(her).unwrap_or_default();

    quiet.retain(|held| held != plugin.id());

    if !allowed {
        quiet.push(plugin.id().clone());
    }

    if !quiet.is_empty() {
        said.quiet.insert(her.clone(), quiet);
    }

    Ok(said.write(files)?)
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
