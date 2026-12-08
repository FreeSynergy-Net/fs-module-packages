//! Pattern: Strategy - which of two releases is newer, where that can be said without a guess.

use std::cmp::Ordering;

use fs_kernel_catalogs::software::{Release, VersionOrder};
use fs_kernel_registry::Keyed;

/// Only `MAJOR.MINOR.PATCH` on both sides is placed; every other pair is `None`, and the flow refuses it.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Strict;

impl Keyed for Strict {
    fn key(&self) -> &'static str {
        "strict"
    }
}

impl VersionOrder for Strict {
    fn compare(&self, a: &Release, b: &Release) -> Ordering {
        self.place(a, b)
            .unwrap_or_else(|| a.as_str().cmp(b.as_str()))
    }

    fn place(&self, a: &Release, b: &Release) -> Option<Ordering> {
        if a == b {
            return Some(Ordering::Equal);
        }
        Some(a.strict()?.cmp(&b.strict()?))
    }
}
