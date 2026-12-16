use std::sync::Arc;

use p02_world::{MAX_PLUGIN_BYTES, Passage, Plugin, WorldDefinition, WorldDefinitionError};
use serde_json::Value;

use crate::discovery::{PackageKind, PackageProblem};
use crate::folder::{FolderFile, FolderRule, folder_files};
use crate::package::{PackageFiles, descriptor};

pub const WORLD_DESCRIPTOR: &str = "project02.world.json";

const WORLD_PLUGINS: &str = "plugins";

const WORLD_LORE: &str = "lore";

const FORMAT: &str = "project02.world.v1";

const MAX_WORLD_DESCRIPTOR_BYTES: usize = 64 * 1024;

static PLUGINS: FolderRule = FolderRule {
    kind: PackageKind::World,
    ending: "js",
    most: 8,
    most_bytes: MAX_PLUGIN_BYTES,
    called: "plugin",
    too_large_to_be: "a plugin",
};

static LORE: FolderRule = FolderRule {
    kind: PackageKind::World,
    ending: "md",
    most: 64,
    most_bytes: 4 * 1024,
    called: "passage",
    too_large_to_be: "a passage",
};

#[derive(Debug, thiserror::Error)]
pub enum ParseWorldError {
    #[error("world package descriptor exceeds the size limit of 64 KiB")]
    TooLarge,
    #[error("world package descriptor must contain valid JSON")]
    NotJson(#[source] serde_json::Error),
    #[error("world package format must be \"{FORMAT}\"")]
    UnsupportedFormat,
    #[error("world package {0}")]
    World(WorldDefinitionError),
}

impl ParseWorldError {
    pub(crate) fn plainly(&self) -> &'static str {
        match self {
            Self::TooLarge => {
                "The character's world in this file is too large for the app to read."
            }
            Self::NotJson(_) | Self::UnsupportedFormat => {
                "This file gives the character's world in a way the app cannot read."
            }
            Self::World(refusal) => refusal.plainly(),
        }
    }
}

pub(crate) fn judge_world(
    files: &impl PackageFiles,
    name: &str,
) -> Result<WorldDefinition, PackageProblem> {
    let bytes = descriptor(files, name, MAX_WORLD_DESCRIPTOR_BYTES, PackageKind::World)?;

    if bytes.len() > MAX_WORLD_DESCRIPTOR_BYTES {
        return Err(ParseWorldError::TooLarge.into());
    }

    let value: Value = serde_json::from_slice(&bytes).map_err(ParseWorldError::NotJson)?;

    if value.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(ParseWorldError::UnsupportedFormat.into());
    }

    let world = WorldDefinition::from_value(&value).map_err(ParseWorldError::World)?;
    let beside = |folder: &str| match name.rsplit_once('/') {
        Some((within, _)) => format!("{within}/{folder}"),
        None => folder.to_owned(),
    };

    Ok(world
        .with_plugins(plugins(files, &beside(WORLD_PLUGINS))?)
        .with_lore(lore(files, &beside(WORLD_LORE))?))
}

fn plugins(files: &impl PackageFiles, folder: &str) -> Result<Vec<Arc<Plugin>>, PackageProblem> {
    let mut plugins: Vec<Arc<Plugin>> = Vec::new();

    for file in folder_files(files, folder, &PLUGINS)? {
        let FolderFile { path, text, .. } = file?;
        let plugin = match Plugin::made(&text) {
            Ok(plugin) => plugin,
            Err(refusal) => return Err(PackageProblem::NotAPlugin(path, refusal)),
        };

        if plugins.iter().any(|earlier| earlier.id() == plugin.id()) {
            return Err(PackageProblem::SecondPlugin {
                id: plugin.id().clone(),
                file: path,
            });
        }

        plugins.push(plugin);
    }

    Ok(plugins)
}

fn lore(files: &impl PackageFiles, folder: &str) -> Result<Vec<Passage>, PackageProblem> {
    folder_files(files, folder, &LORE)?
        .map(|file| {
            let FolderFile { name, path, text } = file?;
            let stem = name
                .rsplit_once('.')
                .map_or(name.as_str(), |(stem, _)| stem);

            Passage::made(stem, &text).map_err(|refusal| PackageProblem::NotAPassage(path, refusal))
        })
        .collect()
}
