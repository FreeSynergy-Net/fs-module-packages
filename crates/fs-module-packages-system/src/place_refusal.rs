//! Why a place or a program is refused.
//!
//! Pattern: Result Object - a typed no; the words are the rows of the trusted-path check.

use std::fmt;

/// Pattern: Result Object - why a path is no trusted program, or no place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PlaceRefusal {
    /// A relative path is no place.
    NotAbsolute,
    /// The program is not below a system place.
    Outside,
    /// A link lies on the way to the program.
    LinkOnTheWay,
    /// Someone but the owner may write to the program (or to a directory on its way).
    WritableByOthers,
    /// A system tool is not owned by root: a tool another person may have changed is never run elevated.
    NotOwnedByRoot,
    /// A program of ours has a level that is owned by somebody who is neither root nor this user.
    NotOwnedByUs,
    /// A tool that is not on the family's closed list of elevatable tools: never run elevated, however harmless its name.
    NotListed,
    /// A shell, an interpreter or a launcher (`sh`, `env`, `python*`, `perl`, `sudo` ...): never run elevated, even when a family lists it.
    Launcher,
    /// The process runs as root (euid 0): root has no person places, never `/root`.
    RunningAsRoot,
    /// The facts of the path could not be read: never trusted.
    Unreadable,
}

impl fmt::Display for PlaceRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotAbsolute => "place-not-absolute",
            Self::Outside => "place-outside-system-places",
            Self::LinkOnTheWay => "place-link-on-the-way",
            Self::WritableByOthers => "place-writable-by-others",
            Self::NotOwnedByRoot => "place-not-owned-by-root",
            Self::NotOwnedByUs => "place-not-owned-by-us",
            Self::NotListed => "place-not-on-the-elevatable-list",
            Self::Launcher => "place-launcher-never-elevated",
            Self::RunningAsRoot => "place-running-as-root",
            Self::Unreadable => "place-unreadable",
        })
    }
}

impl std::error::Error for PlaceRefusal {}
