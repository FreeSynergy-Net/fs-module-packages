//! Pattern: Value object (Newtype) – the names a gate compares: package, release, strict version and target. Each is
//! checked once, here; the rules are those of the catalog (a package name is safe as a file name).

use std::cmp::Ordering;
use std::fmt;

use super::ViewError;

/// Name of a package: 1 to 128 of `A-Z a-z 0-9 . _ -`, not starting with `.` or `-`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Name(String);

impl Name {
    /// A name.
    ///
    /// # Errors
    /// [`ViewError::Name`] when the text is not a plain package name.
    pub fn new(name: &str) -> Result<Self, ViewError> {
        let name = name.trim();
        let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
        let ok = !name.is_empty()
            && name.len() <= 128
            && name.chars().all(plain)
            && !name.starts_with(['.', '-']);
        if ok {
            Ok(Self(name.to_owned()))
        } else {
            Err(ViewError::Name)
        }
    }

    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A version as its publisher wrote it: 1 to 64 of `A-Z a-z 0-9 . _ ~ + -`, starting with a letter or a digit. A
/// version outside our scheme (`26.11_6`) is carried as it is; [`Release::strict`] asks for the scheme.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Release(String);

impl Release {
    /// A release.
    ///
    /// # Errors
    /// [`ViewError::Release`] when the text is not plain.
    pub fn new(text: &str) -> Result<Self, ViewError> {
        let text = text.trim();
        let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '~' | '+' | '-');
        let ok = !text.is_empty()
            && text.len() <= 64
            && text.chars().all(plain)
            && text.starts_with(|c: char| c.is_ascii_alphanumeric());
        if ok {
            Ok(Self(text.to_owned()))
        } else {
            Err(ViewError::Release)
        }
    }

    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The version in our scheme, when it is written in it.
    #[must_use]
    pub fn strict(&self) -> Option<Version> {
        Version::parse(&self.0)
    }
}

impl From<Version> for Release {
    fn from(version: Version) -> Self {
        Self(version.to_string())
    }
}

impl fmt::Display for Release {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The stage of a pre-release; a stage is older than the next one and all are older than the release.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Stage {
    Alpha,
    Beta,
    Rc,
}

/// A version of our scheme: `1.2.3` or `1.2.3-rc.2` (`alpha`, `beta`, `rc`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Version(u64, u64, u64, Option<(Stage, u64)>);

impl Version {
    /// A release version without stage.
    #[must_use]
    pub const fn new(major: u64, minor: u64, patch: u64) -> Self {
        Self(major, minor, patch, None)
    }

    /// The version a text says, `None` when it is not of the scheme.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let (core, pre) = match text.split_once(['-', '~']) {
            Some((c, p)) => (c, Some(p)),
            None => (text, None),
        };
        let mut parts = core.split('.').map(|p| p.parse::<u64>().ok());
        let (major, minor, patch) = (parts.next()??, parts.next()??, parts.next()??);
        parts.next().is_none().then_some(())?;
        let pre = match pre {
            None => None,
            Some(text) => {
                let (stage, n) = text.split_once('.').unwrap_or((text, "0"));
                let stage = match stage {
                    "alpha" => Stage::Alpha,
                    "beta" => Stage::Beta,
                    "rc" => Stage::Rc,
                    _ => return None,
                };
                Some((stage, n.parse().ok()?))
            }
        };
        Some(Self(major, minor, patch, pre))
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.0, self.1, self.2)
            .cmp(&(other.0, other.1, other.2))
            .then_with(|| match (self.3, other.3) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) => a.cmp(&b),
            })
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)?;
        if let Some((stage, n)) = self.3 {
            let stage = match stage {
                Stage::Alpha => "alpha",
                Stage::Beta => "beta",
                Stage::Rc => "rc",
            };
            write!(f, "-{stage}.{n}")?;
        }
        Ok(())
    }
}

/// What a file is built for: `toolchain+architecture+packager`, each part 1 to 48 of `a-z 0-9 - _`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Target(String);

impl Target {
    /// A target from its written form, `linux-gnu+x86_64+rpm`.
    ///
    /// # Errors
    /// [`ViewError::Target`] when it does not have three plain parts.
    pub fn parse(text: &str) -> Result<Self, ViewError> {
        let plain = |part: &str| {
            !part.is_empty()
                && part.len() <= 48
                && part
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_'))
        };
        let parts: Vec<&str> = text.split('+').collect();
        if parts.len() == 3 && parts.iter().all(|p| plain(p)) {
            Ok(Self(text.to_owned()))
        } else {
            Err(ViewError::Target)
        }
    }

    /// The written form.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
