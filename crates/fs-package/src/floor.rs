//! Pattern: Specification – the version an update must be above, in the order the catalog follows.

use std::cmp::Ordering;
use std::fmt;
use std::sync::Arc;

use fs_kernel_registry::Keyed;

use crate::view::Release;
use crate::{Reason, Ruling};

/// Pattern: Strategy – the one question "which is newer" for the releases of one publisher's scheme. [`Keyed::key`] is
/// the name of the scheme.
pub trait ReleaseOrder: Keyed + Send + Sync {
    /// The order of two releases; any two are placed, however they are written.
    fn compare(&self, a: &Release, b: &Release) -> Ordering;

    /// The place of `a` against `b`; `None` when this order cannot say (a release outside its scheme).
    fn place(&self, a: &Release, b: &Release) -> Option<Ordering> {
        Some(self.compare(a, b))
    }
}

/// What the system has now, and how to compare with it. The package manager is not relied on for "never a downgrade".
#[derive(Clone)]
pub struct Floor {
    installed: Release,
    order: Arc<dyn ReleaseOrder>,
}

impl Floor {
    /// Nothing at or below `installed`, compared by `order`.
    #[must_use]
    pub fn new(installed: Release, order: Arc<dyn ReleaseOrder>) -> Self {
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
