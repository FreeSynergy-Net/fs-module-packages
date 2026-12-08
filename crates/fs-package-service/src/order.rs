//! Pattern: Strategy - which of two releases is newer, where that can be said without a guess. One object per version
//! order a catalog may name; an order nobody here knows places nothing.

use std::cmp::Ordering;
use std::sync::Arc;

use fs_kernel_catalogs::software::{OrderKey, Release, VersionOrder};
use fs_kernel_registry::Keyed;

/// The order of an `AppStream` catalog, as far as every reading of it agrees: only `MAJOR.MINOR.PATCH` on both sides
/// is placed; every other pair is `None`, and the flow refuses it.
#[derive(Debug, Clone, Copy, Default)]
struct AppStreamNumbered;

impl Keyed for AppStreamNumbered {
    fn key(&self) -> &'static str {
        "appstream"
    }
}

impl VersionOrder for AppStreamNumbered {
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

/// The order a catalog named.
pub(crate) fn named(key: &OrderKey) -> Option<Arc<dyn VersionOrder>> {
    let all: [Arc<dyn VersionOrder>; 1] = [Arc::new(AppStreamNumbered)];
    all.into_iter().find(|o| key.names(o.as_ref()))
}
