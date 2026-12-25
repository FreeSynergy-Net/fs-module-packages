//! An absolute place.
//!
//! Pattern: Value Object (parse, don't validate) - a directory the family names; a relative path is refused at the edge,
//! once.

use std::path::{Component, Path, PathBuf};

use crate::PlaceRefusal;

/// Pattern: Value Object - an absolute directory.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Anchor(PathBuf);

impl Anchor {
    /// The place `path`.
    ///
    /// # Errors
    /// [`PlaceRefusal::NotAbsolute`]: a relative path is no place.
    pub fn new(path: impl Into<PathBuf>) -> Result<Self, PlaceRefusal> {
        let path = path.into();
        if path.is_absolute() {
            Ok(Self(path))
        } else {
            Err(PlaceRefusal::NotAbsolute)
        }
    }

    /// The path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Whether `other` is this place or lies below it (by path parts, never by text). A `..` in `other` is never below
    /// anything: it could climb out.
    #[must_use]
    pub fn holds(&self, other: &Path) -> bool {
        let climbs = other
            .components()
            .any(|part| matches!(part, Component::ParentDir));
        !climbs && other.starts_with(&self.0)
    }
}
