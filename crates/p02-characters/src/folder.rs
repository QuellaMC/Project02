use std::path::Path;
use std::{error, fmt, io};

use p02_shared::PathEntry;

use crate::discovery::PackageKind;
use crate::package::PackageFiles;

const MAX_NAME: usize = 64;

#[derive(Debug)]
pub(crate) struct FolderRule {
    pub(crate) kind: PackageKind,
    pub(crate) ending: &'static str,
    pub(crate) most: usize,
    pub(crate) most_bytes: usize,
    pub(crate) called: &'static str,
    pub(crate) too_large_to_be: &'static str,
}

#[derive(Debug)]
pub(crate) struct FolderFile {
    pub(crate) name: String,
    pub(crate) path: String,
    pub(crate) text: String,
}

#[derive(Debug)]
pub struct FolderError {
    rule: &'static FolderRule,
    entry: String,
    fault: Fault,
}

#[derive(Debug)]
enum Fault {
    NotAFolder,
    Unreadable(io::Error),
    NotAFile,
    TooMany,
    TooLarge,
    NotText,
}

pub(crate) fn folder_files(
    files: &impl PackageFiles,
    folder: &str,
    rule: &'static FolderRule,
) -> Result<impl Iterator<Item = Result<FolderFile, FolderError>>, FolderError> {
    let at = |entry: &str, fault| FolderError {
        rule,
        entry: entry.to_owned(),
        fault,
    };
    let mut entries = match files.entry(folder) {
        PathEntry::Directory => files
            .list(folder)
            .map_err(|error| at(folder, Fault::Unreadable(error)))?,
        PathEntry::Absent => Vec::new(),
        PathEntry::Unreadable(error) => return Err(at(folder, Fault::Unreadable(error))),
        PathEntry::File | PathEntry::Link | PathEntry::Other => {
            return Err(at(folder, Fault::NotAFolder));
        }
    };

    entries.retain(|(name, _)| !is_passed_over(name));
    entries.sort_by(|(left, _), (right, _)| left.cmp(right));

    let named = entries
        .into_iter()
        .map(|(name, entry)| {
            let path = format!("{folder}/{name}");

            match entry {
                PathEntry::File if is_file_name(&name, rule.ending) => Ok((name, path)),
                PathEntry::Unreadable(error) => Err(at(&path, Fault::Unreadable(error))),
                _ => Err(at(&path, Fault::NotAFile)),
            }
        })
        .collect::<Result<Vec<_>, _>>()?;

    if named.len() > rule.most {
        return Err(at(folder, Fault::TooMany));
    }

    Ok(named
        .into_iter()
        .map(move |(name, path)| folder_file(files, rule, name, path)))
}

/// A file manager leaves dot files in a folder a person opens.
pub(crate) fn is_passed_over(name: &str) -> bool {
    name.starts_with('.')
}

fn is_file_name(name: &str, ending: &str) -> bool {
    name.len() <= MAX_NAME
        && Path::new(name)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case(ending))
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
}

fn folder_file(
    files: &impl PackageFiles,
    rule: &'static FolderRule,
    name: String,
    path: String,
) -> Result<FolderFile, FolderError> {
    let fault = match files.read(&path, rule.most_bytes + 1) {
        Ok(bytes) if bytes.len() > rule.most_bytes => Fault::TooLarge,
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(text) => return Ok(FolderFile { name, path, text }),
            Err(_) => Fault::NotText,
        },
        Err(error) => Fault::Unreadable(error),
    };

    Err(FolderError {
        rule,
        entry: path,
        fault,
    })
}

impl FolderError {
    pub(crate) fn entry(&self) -> &str {
        &self.entry
    }

    pub(crate) fn plainly(&self) -> String {
        let Self { rule, entry, fault } = self;

        match fault {
            Fault::NotAFolder => format!("This file's {entry} is not a folder."),
            Fault::Unreadable(_) => format!("This file's {entry} cannot be read."),
            Fault::NotAFile => format!(
                "This file's {entry} is not a {} file the app can read.",
                rule.called
            ),
            Fault::TooMany => format!("This file's {entry} has more than {} files.", rule.most),
            Fault::TooLarge => format!(
                "This file's {entry} is too large to be {}.",
                rule.too_large_to_be
            ),
            Fault::NotText => format!("This file's {entry} is not text."),
        }
    }
}

impl fmt::Display for FolderError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { rule, entry, fault } = self;
        let kind = rule.kind;

        match fault {
            Fault::NotAFolder => write!(formatter, "{kind} package {entry} must be a folder"),
            Fault::Unreadable(_) => write!(formatter, "{kind} package {entry} could not be read"),
            Fault::NotAFile => write!(
                formatter,
                "{kind} package {entry} must be a file named with 1 to {MAX_NAME} ASCII letters, \
                 digits, '-', '_' or '.', ending in .{}",
                rule.ending
            ),
            Fault::TooMany => write!(
                formatter,
                "{kind} package {entry} must hold {} {} files at most",
                rule.most, rule.called
            ),
            Fault::TooLarge => write!(
                formatter,
                "{kind} package {entry} exceeds the size limit of {} KiB",
                rule.most_bytes / 1024
            ),
            Fault::NotText => write!(formatter, "{kind} package {entry} must be UTF-8 text"),
        }
    }
}

impl error::Error for FolderError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match &self.fault {
            Fault::Unreadable(error) => Some(error),
            _ => None,
        }
    }
}
