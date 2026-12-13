//! A package's folders of text files, each file one part of it: her
//! description's sections, a world's plugins and the passages of its lore.
//! One reader reads any of them by its folder's rule, and one fault says
//! what is wrong with one, in the words that rule gives.

use std::path::Path;
use std::{error, fmt, io};

use p02_shared::PathEntry;

use crate::discovery::PackageKind;
use crate::package::PackageFiles;

/// The longest name of a file in a package's folder of text files.
const MAX_NAME: usize = 64;

/// The rule of a package's folder of text files: the kind of package it is
/// in, what its files' names end in, the most files it holds and the most
/// bytes of one, and the words its faults are said in.
#[derive(Debug)]
pub(crate) struct FolderRule {
    pub(crate) kind: PackageKind,
    /// What its files' names end in, after their last dot, in any case.
    pub(crate) ending: &'static str,
    pub(crate) most: usize,
    pub(crate) most_bytes: usize,
    /// What one of its files is called, as in "a plugin file".
    pub(crate) called: &'static str,
    /// What a file of it that is too large is too large to be, as in "too
    /// large to be a plugin".
    pub(crate) too_large_to_be: &'static str,
}

/// A file of a package's folder of text files: its name there, its path in
/// the package, and its text.
#[derive(Debug)]
pub(crate) struct FolderFile {
    pub(crate) name: String,
    pub(crate) path: String,
    pub(crate) text: String,
}

/// The first rule a package's folder of text files breaks: the entry at
/// fault, the folder or a file in it, by its path in the package, and what
/// is wrong with it.
#[derive(Debug)]
pub struct FolderError {
    rule: &'static FolderRule,
    entry: String,
    fault: Fault,
}

/// What is wrong with an entry of a package's folder of text files.
#[derive(Debug)]
enum Fault {
    NotAFolder,
    Unreadable(io::Error),
    NotAFile,
    TooMany,
    TooLarge,
    NotText,
}

/// The files of `folder` among `files`, a package's folder of text files by
/// `rule`, in the order of their names by their bytes, each read when it is
/// reached; none when there is no such folder. A fault is at the folder
/// when it is not one, cannot be read or holds too many files, and else at
/// the first entry, in that order, that breaks the rule.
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

/// Whether `name`, an entry of a package's folder of files, is passed over:
/// a name beginning with a dot, which a file manager leaves in a folder a
/// person opens.
pub(crate) fn is_passed_over(name: &str) -> bool {
    name.starts_with('.')
}

/// Whether `name` may name a file of a folder whose files' names end in
/// `ending`: at most 64 of the ASCII letters, digits, `-`, `_` and `.`,
/// ending in `.{ending}` in any case.
fn is_file_name(name: &str, ending: &str) -> bool {
    name.len() <= MAX_NAME
        && Path::new(name)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case(ending))
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
}

/// The file at `path`, named `name` in its folder: read only far enough to
/// tell it is too large for `rule`, and UTF-8.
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
    /// The entry at fault, the folder or a file in it, by its path in the
    /// package.
    pub(crate) fn entry(&self) -> &str {
        &self.entry
    }

    /// What is wrong, in plain words naming the entry at fault, for a person
    /// who chose the file rather than wrote it.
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
