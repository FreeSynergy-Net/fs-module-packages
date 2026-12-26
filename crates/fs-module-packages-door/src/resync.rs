//! Pattern: Adapter – the [`Reconcile`] of the programs push as the [`Resync`] port: a ready call is a hello of the workflow host.

use std::sync::{Mutex, PoisonError};

use fs_module_packages_programs::{JobFailure, Reconcile, Reconciled};

use crate::Resync;

/// The reconcile on the hello path (`Reconcile::on_hello`: drain the journal, then the full table; nothing inside the hello spacing).
/// The outcome of the last run is kept, so the service can show a store fault to the person instead of losing it.
pub struct HelloResync<'a> {
    reconcile: Reconcile<'a>,
    last: Mutex<Option<Result<Reconciled, JobFailure>>>,
}

impl<'a> HelloResync<'a> {
    /// The resync over `reconcile`.
    #[must_use]
    pub const fn new(reconcile: Reconcile<'a>) -> Self {
        Self {
            reconcile,
            last: Mutex::new(None),
        }
    }

    /// The reconcile itself (the service also runs it once after its own start).
    #[must_use]
    pub const fn reconcile(&self) -> &Reconcile<'a> {
        &self.reconcile
    }

    /// The outcome of the last ready call, if there was one.
    #[must_use]
    pub fn last(&self) -> Option<Result<Reconciled, JobFailure>> {
        self.last
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Resync for HelloResync<'_> {
    fn resync(&self) {
        let outcome = self.reconcile.on_hello();
        *self.last.lock().unwrap_or_else(PoisonError::into_inner) = Some(outcome);
    }
}
