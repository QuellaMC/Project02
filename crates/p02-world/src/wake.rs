//! Whether a plugin of her world wakes her, and when one next does.
//! `plugins.json`, among the living world's files, holds what the person
//! said of the world's plugins: under `quiet`, for each character by id,
//! the plugins they said may not wake her. A plugin whose manifest says it
//! wakes her does unless they said it may not, at each of its rings for
//! her or for everyone living there. Its rings ring when her world is read
//! whether it may or not.

use std::collections::BTreeMap;

use p02_contracts::{LeasedFiles, StoreError};
use p02_core::Timestamp;
use p02_shared::Identifier;
use serde::Deserialize;
use serde_json::json;

use crate::definition::WorldDefinition;
use crate::kept::Kept;

const PATH: &str = "plugins.json";

/// What the person said of the world's plugins: for each character, by
/// id, the plugins that may not wake her, by id.
#[derive(Debug)]
struct Said {
    quiet: BTreeMap<Identifier, Vec<Identifier>>,
}

/// Why the person's say on whether a plugin may wake her is not kept, said
/// to them, or the world's files failing.
#[derive(Debug, thiserror::Error)]
pub enum WakeError {
    #[error("there is no plugin \"{0}\" in her world")]
    NoPlugin(String),
    /// A plugin that does not say it wakes her, by its name: its rings
    /// give her no moment, so there is nothing to let it do.
    #[error("{0} cannot wake her, so there is nothing to change")]
    CannotWake(String),
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl Said {
    /// What `files` keep, read forgivingly: no file, or a `quiet` that does
    /// not read, is nothing said.
    fn read(files: &dyn LeasedFiles) -> Result<Self, StoreError> {
        Ok(Self {
            quiet: files
                .read_json(PATH)?
                .and_then(|said| BTreeMap::deserialize(said.get("quiet")?).ok())
                .unwrap_or_default(),
        })
    }

    /// Replaces what `files` keep with this, whole.
    fn write(&self, files: &mut dyn LeasedFiles) -> Result<(), StoreError> {
        files.write_json(PATH, &json!({"quiet": self.quiet}))
    }

    /// Whether the person said the plugin of id `plugin` may not wake `her`.
    fn quiets(&self, her: &Identifier, plugin: &Identifier) -> bool {
        self.quiet
            .get(her)
            .is_some_and(|quiet| quiet.contains(plugin))
    }
}

/// When a plugin of her world next wakes `her`, as `files`, the world's,
/// keep it: the soonest ring for her or for everyone living there, of the
/// plugins of `package`, the world's, whose manifests say they wake her and
/// that the person did not say may not; none when there is none, or no
/// package is at hand. Read without running any ring.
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
    let mut next = None;

    for plugin in package.map(WorldDefinition::plugins).unwrap_or_default() {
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

/// Lets the plugin of id `plugin` of `package`, her world's, wake `her`,
/// or not, as the person says, in `files`, the world's: their say is kept
/// with her world. While it may not, its rings still ring when her world
/// is read, and none of them wakes her.
///
/// # Errors
///
/// [`WakeError::NoPlugin`] for a plugin her world does not have, as none
/// while no package is at hand, [`WakeError::CannotWake`] for one that does
/// not say it wakes her, or the store's.
pub fn let_wake(
    files: &mut dyn LeasedFiles,
    package: Option<&WorldDefinition>,
    her: &Identifier,
    plugin: &str,
    allowed: bool,
) -> Result<(), WakeError> {
    let plugin = package
        .map(WorldDefinition::plugins)
        .unwrap_or_default()
        .iter()
        .find(|held| held.id().as_str() == plugin)
        .ok_or_else(|| WakeError::NoPlugin(plugin.to_owned()))?;

    if !plugin.wakes() {
        return Err(WakeError::CannotWake(plugin.name().to_owned()));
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
    use std::sync::Arc;

    use serde_json::Value;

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
