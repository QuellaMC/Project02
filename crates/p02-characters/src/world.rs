//! A world's package: a folder of its own, named by the world's id, whose
//! descriptor says what the world is, and beside it the plugins it comes
//! with. It is found as a character's package is, a character file may
//! bring it, and the world's living one is made from it.

use std::io;
use std::path::Path;
use std::sync::Arc;

use p02_shared::{Identifier, PathEntry, sentence};
use p02_world::{MAX_PLUGIN_BYTES, Plugin, WorldDefinition, WorldDefinitionError};
use serde_json::Value;

use crate::discovery::{PackageKind, PackageProblem};
use crate::package::{PackageFiles, descriptor};

/// The file that says what a world is, the one every world package has.
pub const WORLD_DESCRIPTOR: &str = "project02.world.json";

/// The folder beside a world's descriptor that holds its plugins, a file
/// each.
pub const WORLD_PLUGINS: &str = "plugins";

const FORMAT: &str = "project02.world.v1";

/// The most a world's descriptor may weigh.
const MAX_WORLD_DESCRIPTOR_BYTES: usize = 64 * 1024;

const MAX_PLUGINS: usize = 8;
const MAX_PLUGIN_NAME: usize = 64;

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

/// Why the plugins beside a world's descriptor are not its plugins, each
/// naming the entry of its folder at fault by its path there.
#[derive(Debug, thiserror::Error)]
pub enum PluginsError {
    #[error("world package {0} must be a folder")]
    NotAFolder(String),
    #[error("world package {0} could not be read")]
    UnreadableFolder(String, #[source] io::Error),
    #[error(
        "world package {0} must be a file named with 1 to 64 ASCII letters, digits, '-', '_' or \
         '.', ending in .js"
    )]
    NotAPluginFile(String),
    #[error("world package {0} is a ninth plugin, and a world holds 8 at most")]
    TooMany(String),
    #[error("world package {0} could not be read")]
    Unreadable(String, #[source] io::Error),
    #[error("world package {0} exceeds the size limit of {kib} KiB", kib = MAX_PLUGIN_BYTES / 1024)]
    TooLarge(String),
    #[error("world package {0} must be UTF-8 text")]
    NotText(String),
    /// A file that makes no plugin, in the words of the first rule it
    /// breaks.
    #[error("world package {0} is not a plugin: {1}")]
    NotAPlugin(String, String),
    #[error("world package {file} is a second plugin \"{id}\"")]
    SameId { file: String, id: Identifier },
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

impl PluginsError {
    /// The entry of the world's folder at fault, by its path there.
    pub(crate) fn file(&self) -> &str {
        match self {
            Self::NotAFolder(file)
            | Self::UnreadableFolder(file, _)
            | Self::NotAPluginFile(file)
            | Self::TooMany(file)
            | Self::Unreadable(file, _)
            | Self::TooLarge(file)
            | Self::NotText(file)
            | Self::NotAPlugin(file, _)
            | Self::SameId { file, .. } => file,
        }
    }

    /// The rule broken, in plain words naming the entry at fault, for a
    /// person who chose the character file that brings the world rather
    /// than wrote it.
    pub(crate) fn plainly(&self) -> String {
        let file = self.file();

        match self {
            Self::NotAFolder(_) => format!("This file's {file} is not a folder."),
            Self::UnreadableFolder(..) | Self::Unreadable(..) => {
                format!("This file's {file} cannot be read.")
            }
            Self::NotAPluginFile(_) => {
                format!("This file's {file} is not a plugin file the app can read.")
            }
            Self::TooMany(_) => {
                format!("This file's {file} is a ninth plugin, and a world has 8 at most.")
            }
            Self::TooLarge(_) => format!("This file's {file} is too large to be a plugin."),
            Self::NotText(_) => format!("This file's {file} is not text."),
            Self::NotAPlugin(_, refusal) => sentence(&format!(
                "This file's {file} is not a plugin the app can use: {refusal}"
            )),
            Self::SameId { id, .. } => {
                format!("This file's {file} is a second plugin with the id \"{id}\".")
            }
        }
    }
}

/// The world the descriptor at `name` among `files` says, with the plugins
/// beside it: a file and never a link, read only far enough to tell it is
/// too large, of the world package's format, and then read by the world's
/// own rules, what it holds that they do not know passed over.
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
    let folder = match name.rsplit_once('/') {
        Some((within, _)) => format!("{within}/{WORLD_PLUGINS}"),
        None => WORLD_PLUGINS.to_owned(),
    };

    Ok(world.with_plugins(plugins(files, &folder)?))
}

/// The plugins the files of `folder` make, in the order of their names by
/// their bytes, each a `.js` file of at most 256 KiB of UTF-8, 8 at most
/// and no two of one id; none when there is no such folder. A name
/// beginning with a dot, which a file manager leaves in a folder a person
/// opens, is passed over.
fn plugins(files: &impl PackageFiles, folder: &str) -> Result<Vec<Arc<Plugin>>, PluginsError> {
    match files.entry(folder) {
        PathEntry::Directory => {}
        PathEntry::Absent => return Ok(Vec::new()),
        PathEntry::Unreadable(error) => {
            return Err(PluginsError::UnreadableFolder(folder.to_owned(), error));
        }
        PathEntry::File | PathEntry::Link | PathEntry::Other => {
            return Err(PluginsError::NotAFolder(folder.to_owned()));
        }
    }

    let mut entries = files
        .list(folder)
        .map_err(|error| PluginsError::UnreadableFolder(folder.to_owned(), error))?;

    entries.retain(|(name, _)| !name.starts_with('.'));
    entries.sort_by(|(left, _), (right, _)| left.cmp(right));

    let named = entries
        .into_iter()
        .map(|(name, entry)| {
            let file = format!("{folder}/{name}");

            match entry {
                PathEntry::File if is_plugin_name(&name) => Ok(file),
                PathEntry::Unreadable(error) => Err(PluginsError::Unreadable(file, error)),
                _ => Err(PluginsError::NotAPluginFile(file)),
            }
        })
        .collect::<Result<Vec<_>, _>>()?;

    if let Some(ninth) = named.get(MAX_PLUGINS) {
        return Err(PluginsError::TooMany(ninth.clone()));
    }

    let mut plugins: Vec<Arc<Plugin>> = Vec::with_capacity(named.len());

    for file in named {
        let plugin = plugin(files, &file)?;

        if plugins.iter().any(|earlier| earlier.id() == plugin.id()) {
            return Err(PluginsError::SameId {
                id: plugin.id().clone(),
                file,
            });
        }

        plugins.push(plugin);
    }

    Ok(plugins)
}

/// Whether `name`, which does not begin with a dot, is a plugin file's: at
/// most 64 of the ASCII letters, digits, `-`, `_` and `.`, ending in `.js`
/// in any case.
fn is_plugin_name(name: &str) -> bool {
    name.len() <= MAX_PLUGIN_NAME
        && Path::new(name)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("js"))
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
}

/// The plugin the file at `file` makes: read only far enough to tell it is
/// too large, then made from its text.
fn plugin(files: &impl PackageFiles, file: &str) -> Result<Arc<Plugin>, PluginsError> {
    let bytes = match files.read(file, MAX_PLUGIN_BYTES + 1) {
        Ok(bytes) if bytes.len() > MAX_PLUGIN_BYTES => {
            return Err(PluginsError::TooLarge(file.to_owned()));
        }
        Ok(bytes) => bytes,
        Err(error) => return Err(PluginsError::Unreadable(file.to_owned(), error)),
    };
    let Ok(text) = String::from_utf8(bytes) else {
        return Err(PluginsError::NotText(file.to_owned()));
    };

    Plugin::made(&text).map_err(|refusal| PluginsError::NotAPlugin(file.to_owned(), refusal))
}
