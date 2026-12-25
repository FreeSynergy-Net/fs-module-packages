//! Pattern: Value object (Newtype) – the name and the version of a package. Copied from `fs-kernel-catalogs` (`software::ids`)
//! so this crate is a leaf; the copy in the catalogs crate is deleted when it depends on this one (K2).

/// Name of a package (an `AppStream` id): 1 to 128 of `A-Z a-z 0-9 . _ -`, not starting with `.` or `-`, so it is
/// safe as a file name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageName(String);

/// Why a text is no package name (typed, for rows and for the people who typed it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PackageNameRefusal {
    /// Empty, longer than 128 bytes, or a character outside `A-Z a-z 0-9 . _ -` (this covers a path: `/` is none of them).
    NotPlain,
    /// Starts with `-` (an option for the package tool) or `.`.
    LeadingDashOrDot,
    /// Ends like a package FILE (`.rpm`, `.deb`, `.tar.gz`, `.tgz`, `.tar.zst`): `dnf` and `apt` read such a text as a LOCAL FILE, not as a
    /// name from the repositories, so it is never a name.
    LooksLikeAFile,
}

/// Endings that make `dnf`, `apt` and their kin read a name as a local file.
const FILE_ENDINGS: &[&str] = &[".rpm", ".deb", ".tar.gz", ".tgz", ".tar.zst"];

impl PackageName {
    /// Creates a name; `None` when it is not a plain name (the reason is [`PackageName::parse`]).
    #[must_use]
    pub fn new(name: &str) -> Option<Self> {
        Self::parse(name).ok()
    }

    /// Creates a name or says why not.
    ///
    /// # Errors
    /// The text is no plain package name.
    pub fn parse(name: &str) -> Result<Self, PackageNameRefusal> {
        let name = name.trim();
        let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
        if name.is_empty() || name.len() > 128 || !name.chars().all(plain) {
            return Err(PackageNameRefusal::NotPlain);
        }
        if name.starts_with(['.', '-']) {
            return Err(PackageNameRefusal::LeadingDashOrDot);
        }
        let lower = name.to_ascii_lowercase();
        if FILE_ENDINGS.iter().any(|ending| lower.ends_with(ending)) {
            return Err(PackageNameRefusal::LooksLikeAFile);
        }
        Ok(Self(name.to_owned()))
    }

    /// The name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Stage of a pre-release, ordered `alpha < beta < rc`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    /// `alpha`.
    Alpha,
    /// `beta`.
    Beta,
    /// Release candidate.
    Rc,
}

/// A pre-release part such as `rc.2`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pre(pub Stage, pub u64);

/// `major.minor.patch` with an optional pre-release (`-rc.2`, also written `~rc.2` in `AppStream`/rpm style).
/// A pre-release is older than the release it precedes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Version(pub u64, pub u64, pub u64, pub Option<Pre>);

impl Version {
    /// A release version without pre-release part.
    #[must_use]
    pub const fn new(major: u64, minor: u64, patch: u64) -> Self {
        Self(major, minor, patch, None)
    }

    /// Parses `1.2.3`, `1.2.3-rc.2`, `1.2.3~beta`; `None` for anything else. Every number is canonical: ASCII digits only,
    /// no sign (`1.+2.3`) and no leading zero (`01.2.3`), so what parses reads back the same through `Display`
    /// (`1.2.3~beta` reads back as `1.2.3-beta.0`, the same version).
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let (core, pre) = match text.split_once(['-', '~']) {
            Some((c, p)) => (c, Some(p)),
            None => (text, None),
        };
        let mut parts = core.split('.').map(canonical_number);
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
                Some(Pre(stage, canonical_number(n)?))
            }
        };
        Some(Self(major, minor, patch, pre))
    }
}

/// A number as written canonically: digits only, no sign, no leading zero (`0` is fine), fits in `u64`.
fn canonical_number(text: &str) -> Option<u64> {
    let digits = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    (digits && (text == "0" || !text.starts_with('0')))
        .then(|| text.parse().ok())
        .flatten()
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        use std::cmp::Ordering::{Equal, Greater, Less};
        (self.0, self.1, self.2)
            .cmp(&(other.0, other.1, other.2))
            .then_with(|| match (self.3, other.3) {
                (None, None) => Equal,
                (None, Some(_)) => Greater,
                (Some(_), None) => Less,
                (Some(a), Some(b)) => a.cmp(&b),
            })
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)?;
        if let Some(Pre(stage, n)) = self.3 {
            let s = match stage {
                Stage::Alpha => "alpha",
                Stage::Beta => "beta",
                Stage::Rc => "rc",
            };
            write!(f, "-{s}.{n}")?;
        }
        Ok(())
    }
}
