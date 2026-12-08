//! Pattern: Specification – the version an update must be above, in the order the catalog follows.

use std::cmp::Ordering;
use std::fmt;
use std::sync::Arc;

use fs_kernel_catalogs::software::{Release, VersionOrder};

use crate::{Reason, Ruling};

/// What the system has now, and how to compare with it. The package manager is not relied on for "never a downgrade".
#[derive(Clone)]
pub struct Floor {
    installed: Release,
    order: Arc<dyn VersionOrder>,
}

impl Floor {
    /// Nothing at or below `installed`, compared by `order`.
    #[must_use]
    pub fn new(installed: Release, order: Arc<dyn VersionOrder>) -> Self {
        Self { installed, order }
    }

    /// The same order over what is installed at another moment.
    #[must_use]
    pub fn at(&self, installed: Release) -> Self {
        Self::new(installed, self.order.clone())
    }

    /// Only a release that is surely newer passes.
    #[must_use]
    pub fn rule(&self, next: &Release) -> Ruling {
        match self.order.place(next, &self.installed) {
            Some(Ordering::Greater) => Ruling::Pass,
            Some(Ordering::Less | Ordering::Equal) => Ruling::Refuse(Reason::new("not-newer")),
            None => Ruling::CannotDecide(Reason::new("versions-not-ordered")),
        }
    }
}

impl fmt::Debug for Floor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Floor({} by {})", self.installed, self.order.key())
    }
}
