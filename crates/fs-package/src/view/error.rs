//! Pattern: Value object – why a fact does not fit the view. Closed, and it never carries the input: the text may come
//! from a catalog file that nobody has checked yet.

use std::fmt;

/// Why a fact is no part of an [`OfferView`](super::OfferView).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ViewError {
    /// Not a package name.
    Name,
    /// Not a release.
    Release,
    /// Not a target `toolchain+architecture+packager`.
    Target,
    /// A free text that is too long or has control characters.
    Text,
    /// An address that is too long or has control characters.
    Address,
    /// More releases, files, mirrors or requirements than the view takes.
    TooMany,
    /// A name listed twice where each may appear once (a required offer).
    Doubled,
}

impl fmt::Display for ViewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Name => "not a package name",
            Self::Release => "not a release",
            Self::Target => "not a target",
            Self::Text => "a text that is too long or not plain",
            Self::Address => "an address that is too long or not plain",
            Self::TooMany => "more entries than the view takes",
            Self::Doubled => "a name listed twice",
        })
    }
}

impl std::error::Error for ViewError {}
