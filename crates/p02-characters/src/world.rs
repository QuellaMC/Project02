//! A world's package: a folder of its own, named by the world's id, whose
//! descriptor says what the world is. It is found as a character's package
//! is, a character file may bring it, and the world's living one is made
//! from it.

use p02_world::{WorldDefinition, WorldDefinitionError};
use serde_json::Value;

use crate::discovery::{PackageKind, PackageProblem};
use crate::package::{PackageFiles, descriptor};

/// The file that says what a world is, the one every world package has.
pub const WORLD_DESCRIPTOR: &str = "project02.world.json";

const FORMAT: &str = "project02.world.v1";

/// The most a world's descriptor may weigh.
const MAX_WORLD_DESCRIPTOR_BYTES: usize = 64 * 1024;

/// The first rule a world's descriptor breaks, in the order they are
/// checked.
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
    /// The rule broken, in plain words, for a person who chose the
    /// character file that brings the world rather than wrote it.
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

/// The world the descriptor at `name` among `files` says, with its bytes
/// as they were read: a file and never a link, read only far enough to
/// tell it is too large, of the world package's format, and then read by
/// the world's own rules, what it holds that they do not know passed over.
pub(crate) fn judge_world(
    files: &impl PackageFiles,
    name: &str,
) -> Result<(WorldDefinition, Vec<u8>), PackageProblem> {
    let bytes = descriptor(files, name, MAX_WORLD_DESCRIPTOR_BYTES, PackageKind::World)?;

    if bytes.len() > MAX_WORLD_DESCRIPTOR_BYTES {
        return Err(ParseWorldError::TooLarge.into());
    }

    let value: Value = serde_json::from_slice(&bytes).map_err(ParseWorldError::NotJson)?;

    if value.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(ParseWorldError::UnsupportedFormat.into());
    }

    let world = WorldDefinition::from_value(&value).map_err(ParseWorldError::World)?;

    Ok((world, bytes))
}
