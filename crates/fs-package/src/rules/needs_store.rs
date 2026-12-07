//! Pattern: Strategy – refuses an offer that wants a newer module.

use fs_kernel_catalogs::registry::Keyed;
use fs_kernel_catalogs::software::Release;

use crate::{Gate, Reason, Ruling, Subject};

/// `needs-store`: `fs:min-store` is newer than the version of this module. Absent or empty passes. A version that is
/// not in our own scheme (`MAJOR.MINOR.PATCH`) cannot be compared, so it is not guessed.
#[derive(Debug, Clone, Copy, Default)]
pub struct NeedsStore;

impl Keyed for NeedsStore {
    fn key(&self) -> &'static str {
        "needs-store"
    }
}

impl Gate for NeedsStore {
    fn ask(&self, subject: &Subject<'_>) -> Ruling {
        let Some(wanted) = subject
            .offer
            .properties
            .get("fs:min-store")
            .filter(|w| !w.is_empty())
        else {
            return Ruling::Pass;
        };
        let Some(want) = Release::new(wanted).and_then(|r| r.strict()) else {
            return Ruling::CannotDecide(Reason::new("min-store-unreadable").with(wanted));
        };
        let Some(own) = subject.machine.store.strict() else {
            return Ruling::CannotDecide(Reason::new("store-version-unreadable"));
        };
        if want > own {
            Ruling::Refuse(Reason::new("needs-store").with(wanted))
        } else {
            Ruling::Pass
        }
    }
}
