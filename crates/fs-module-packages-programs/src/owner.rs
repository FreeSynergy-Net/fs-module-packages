//! The owner of a set of programs: the pair of package kind and package.
//!
//! Pattern: Value Object (parsed once at the edge) and a table of data (which family may use which kind). Two kinds may carry the same package id, so the package alone is no
//! owner: every word, every sync entry and every key of the package host's store names the pair.
use std::fmt;

use fs_core_value::{CheckedName as _, PackageName};

/// The names of the package kinds the package host knows: the ONE place they are written (data; a rename of a kind is a change of
/// this list only, and every other place reads it through [`PackageKind::known`] or [`PackageKind::parse`]).
const KIND_NAMES: &[&str] = &["rpm", "deb", "own-files"];

/// Which OS family uses which package kind: the ONE table of it (data). The root family `os` means every family may use the kind.
const FAMILY_KINDS: &[(&str, &str)] = &[("fedora", "rpm"), ("debian", "deb"), ("os", "own-files")];

/// The family that stands for every family in [`FAMILY_KINDS`].
const EVERY_FAMILY: &str = "os";

/// The kind of a package: which package system installed it. A name of the known list, parsed once from text.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PackageKind(&'static str);

/// A text that is no known package kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageKindRefusal(pub String);

impl PackageKind {
    /// The kind of its text, compared byte for byte with the known names.
    ///
    /// # Errors
    /// A text that is not a known kind.
    pub fn parse(text: &str) -> Result<Self, PackageKindRefusal> {
        KIND_NAMES
            .iter()
            .find(|name| **name == text)
            .map(|name| Self(name))
            .ok_or_else(|| PackageKindRefusal(text.to_owned()))
    }

    /// Every known kind, in the order of the list.
    pub fn known() -> impl Iterator<Item = Self> {
        KIND_NAMES.iter().map(|name| Self(name))
    }

    /// The table of families and kinds, as pairs of family name and kind.
    pub fn family_table() -> impl Iterator<Item = (&'static str, Self)> {
        FAMILY_KINDS
            .iter()
            .filter_map(|(family, kind)| Some((*family, Self::parse(kind).ok()?)))
    }

    /// The kind may be used on an OS of `family`: the table names the pair, or names the kind for the root family `os`.
    #[must_use]
    pub fn fits_family(&self, family: &str) -> bool {
        FAMILY_KINDS
            .iter()
            .any(|(named, kind)| *kind == self.0 && (*named == family || *named == EVERY_FAMILY))
    }

    /// The text of the kind, as the wire and the store carry it.
    #[must_use]
    pub const fn text(&self) -> &'static str {
        self.0
    }
}

impl fmt::Display for PackageKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0)
    }
}

/// The owner of programs: a package of one kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Owner {
    /// The kind.
    pub kind: PackageKind,
    /// The package.
    pub package: PackageName,
}

impl Owner {
    /// The owner `package` of `kind`.
    #[must_use]
    pub const fn new(kind: PackageKind, package: PackageName) -> Self {
        Self { kind, package }
    }
}

impl fmt::Display for Owner {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} {}", self.kind, self.package.as_str())
    }
}
