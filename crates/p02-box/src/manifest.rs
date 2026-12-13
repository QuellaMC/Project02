//! What every script's manifest says of itself, whichever host reads it:
//! its id, its name, a summary, its version, and the icon and the tint it
//! is drawn with; the rules they keep, and the sentence each broken rule is
//! said in. What else a manifest says is its host's to read.

use std::fmt;

use p02_shared::Identifier;

/// What a script's manifest says of itself, as its host read it.
#[derive(Debug)]
pub struct Itself<'a> {
    pub id: &'a Identifier,
    pub name: &'a str,
    pub summary: &'a str,
    pub version: &'a str,
    pub icon: &'a str,
    pub tint: &'a str,
}

/// The rule a member of a script's manifest breaks.
#[derive(Debug)]
pub enum MemberError {
    IdCase,
    /// A member that must hold words, by its place in the manifest.
    Blank(String),
    /// A member that must hold one line of words, by its place in the
    /// manifest.
    NotOneLine(String),
    Version,
}

impl Itself<'_> {
    /// Refuses what the manifest says of itself for the first rule it
    /// breaks: an id in lowercase, since an id names the files its host
    /// keeps for the script and a volume that folds case, the default on
    /// macOS and Windows, would give two ids one file; a name that is not
    /// blank; a summary of one line that is not blank; a version of three
    /// numbers; and an icon and a tint that are not blank.
    ///
    /// # Errors
    ///
    /// [`MemberError`] for the first rule it breaks, in that order.
    pub fn check(&self) -> Result<(), MemberError> {
        if self.id.as_str() != self.id.collision_key() {
            return Err(MemberError::IdCase);
        }

        not_blank("name", self.name)?;
        one_line("summary", self.summary)?;

        if version_numbers(self.version).is_none() {
            return Err(MemberError::Version);
        }

        not_blank("icon", self.icon)?;
        not_blank("tint", self.tint)
    }
}

impl fmt::Display for MemberError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IdCase => formatter.write_str("manifest id must be in lowercase"),
            Self::Blank(place) => write!(formatter, "manifest {place} must not be blank"),
            Self::NotOneLine(place) => {
                write!(
                    formatter,
                    "manifest {place} must be one line that is not blank"
                )
            }
            Self::Version => formatter
                .write_str("manifest version must be three numbers with dots, such as 1.0.0"),
        }
    }
}

impl std::error::Error for MemberError {}

/// Refuses `text`, what the manifest holds at `place`, when it is blank.
///
/// # Errors
///
/// [`MemberError::Blank`] when it is.
pub fn not_blank(place: &str, text: &str) -> Result<(), MemberError> {
    if is_blank(text) {
        Err(MemberError::Blank(place.to_owned()))
    } else {
        Ok(())
    }
}

/// Refuses `text`, what the manifest holds at `place`, unless it is one
/// line that is not blank.
///
/// # Errors
///
/// [`MemberError::NotOneLine`] when it is not.
pub fn one_line(place: &str, text: &str) -> Result<(), MemberError> {
    if is_one_line(text) {
        Ok(())
    } else {
        Err(MemberError::NotOneLine(place.to_owned()))
    }
}

#[must_use]
pub fn is_blank(text: &str) -> bool {
    text.trim().is_empty()
}

/// Whether `text` is one line that is not blank.
#[must_use]
pub fn is_one_line(text: &str) -> bool {
    !is_blank(text) && !text.contains(['\n', '\r'])
}

/// The three numbers of `version`, as `1.0.0` writes them with dots, each
/// written as the number it is; none for anything else.
#[must_use]
pub fn version_numbers(version: &str) -> Option<[u32; 3]> {
    let mut read = [0; 3];
    let mut written = version.split('.');

    for number in &mut read {
        let text = written.next()?;

        *number = text.parse().ok()?;

        if number.to_string() != text {
            return None;
        }
    }

    written.next().is_none().then_some(read)
}
