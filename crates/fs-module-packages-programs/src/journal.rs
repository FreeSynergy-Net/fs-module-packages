//! The replay of the journal of withdraws.
//!
//! Pattern: Transactional Outbox (the drain side). The journal is drained at the start of the package service, at every hello of
//! the workflow host, and before any new install call. Every entry is sent again (with the module's own seat stamp: the job whose
//! call was its parent is gone, and the table generation the store holds now) until it is `Accepted` or `Refused(Stale)` (a newer job owns the package); then it is deleted. An
//! entry older than the stale bound is not sent and not deleted: it is returned as a notice for the person.
use crate::ports::Ports;
use crate::{Answer, CallContext, Change, Reason, StaleWithdraw, StoreFault};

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

    /// Drain the journal under the lock of the store.
    ///
    /// # Errors
    /// The store could not be read or written.
    pub fn drain(&self) -> Result<Drained, StoreFault> {
        let _held = self.ports.store.lock().hold();
        self.drain_held()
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
        Ok(drained)
    }
}
