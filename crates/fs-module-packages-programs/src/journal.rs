//! The replay of the journal of withdraws.
//!
//! Pattern: Transactional Outbox (the drain side). The journal is drained at the start of the package service, at every hello of
//! the workflow host, and before any new install call. Every entry is sent again (with the module's own seat stamp: the job whose
//! call was its parent is gone, and the table generation the store holds now) until it is `Accepted` or `Refused(Stale)` (a newer job owns the package); then it is deleted. An
//! entry older than the stale bound is not sent and not deleted: it is returned as a notice for the person. A drain on its own never
//! waits for a running job (which holds the lock across the system install): it is [`DrainFailure::Busy`], and the job drained
//! the journal itself before its first call. Every drain writes what it left in the journal on the health board.
use crate::ports::Ports;
use crate::sync::release;
use crate::{Answer, CallContext, Change, Reason, StaleWithdraw, StoreFault, Withdraws};

/// Why a drain on its own did not run.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DrainFailure {
    /// A job or a sync holds the lock now; nothing was sent (that job or sync drains the journal itself).
    Busy,
    /// The store could not be read or written.
    Store(StoreFault),
}

impl From<StoreFault> for DrainFailure {
    fn from(fault: StoreFault) -> Self {
        Self::Store(fault)
    }
}

/// What one drain did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Drained {
    /// Entries answered and deleted.
    pub answered: usize,
    /// Entries sent but not answered; they stay.
    pub waiting: usize,
    /// Entries older than the stale bound; they stay and are shown.
    pub stale: Vec<StaleWithdraw>,
}

/// The journal of withdraws of one package host.
pub struct Journal<'a> {
    ports: Ports<'a>,
}

impl<'a> Journal<'a> {
    /// The journal behind `ports`.
    #[must_use]
    pub const fn new(ports: Ports<'a>) -> Self {
        Self { ports }
    }

    /// Drain the journal under the lock of the store, if nobody holds it now.
    ///
    /// # Errors
    /// [`DrainFailure::Busy`] when a job or a sync holds the lock; [`DrainFailure::Store`] when the store could not be read or
    /// written.
    pub fn drain(&self) -> Result<Drained, DrainFailure> {
        let held = self
            .ports
            .store
            .lock()
            .try_hold()
            .map_err(|_| DrainFailure::Busy)?;
        let done = self.drain_held().map_err(DrainFailure::from);
        release(self.ports, held);
        done
    }

    /// Drain the journal; the caller holds the lock.
    pub(crate) fn drain_held(&self) -> Result<Drained, StoreFault> {
        let mut drained = Drained::default();
        let now = self.ports.clock.now();
        let table = self.ports.store.table_generation()?;
        for entry in self.ports.store.journal()? {
            let age = now.duration_since(entry.journalled).unwrap_or_default();
            if age >= self.ports.bounds.stale_journal() {
                drained.stale.push(StaleWithdraw {
                    owner: entry.owner,
                    journalled: entry.journalled,
                });
                continue;
            }
            match self.ports.host.uninstall(
                &CallContext::ModuleSeat,
                &entry.owner,
                entry.generation,
                table,
            ) {
                Answer::Accepted | Answer::Refused(Reason::Stale) => {
                    self.ports
                        .store
                        .write(&[Change::DeleteWithdraw(entry.owner, entry.generation)])?;
                    drained.answered += 1;
                }
                Answer::Refused(_) | Answer::Unreachable => drained.waiting += 1,
            }
        }
        self.ports
            .store
            .lock()
            .health()
            .journal_drained(Withdraws::left_by(&drained));
        Ok(drained)
    }
}
