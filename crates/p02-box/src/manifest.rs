use std::fmt;

use p02_shared::Identifier;

#[derive(Debug)]
pub struct Itself<'a> {
    pub id: &'a Identifier,
    pub name: &'a str,
    pub summary: &'a str,
    pub version: &'a str,
    pub icon: &'a str,
    pub tint: &'a str,
}

#[derive(Debug)]
pub enum MemberError {
    IdCase,
    Blank(String),
    NotOneLine(String),
    Version,
}

impl Itself<'_> {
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

pub fn not_blank(place: &str, text: &str) -> Result<(), MemberError> {
    if is_blank(text) {
        Err(MemberError::Blank(place.to_owned()))
    } else {
        Ok(())
    }
}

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

#[must_use]
pub fn is_one_line(text: &str) -> bool {
    !is_blank(text) && !text.contains(['\n', '\r'])
}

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
