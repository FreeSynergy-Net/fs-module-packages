//! The health of the push: what the last sync came to and what the journal holds, for the service's health line.
//!
//! Pattern: Value Object ([`Health`], [`SyncOutcome`]: a closed set) kept in ONE place, a [`HealthBoard`] inside the
//! [`JobLock`](crate::JobLock), and a Port ([`HealthLine`]) the service reads it through. EVERY sync writes its outcome there: the
//! sync after a start, the sync that answers a hello, and the sync a job sends when it releases the lock after a hello found it
//! busy (nobody waits for that one, so the board is the only place its outcome reaches). Every drain of the journal writes what is
//! left in it. Nothing here prints or sends: the service renders the snapshot.
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use crate::{Answer, Cause, Drained, JobFailure, Notice, Reason, Reconciled};

/// What one sync came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SyncOutcome {
    /// Every page was accepted.
    Accepted,
    /// No page was sent, for the reason the notice gives.
    Notice(Notice),
    /// A page was refused; the pages after it were not sent.
    Refused(Reason),
    /// A page was not answered; the pages after it were not sent.
    Unreachable,
    /// The package host's own store could not be read or written; nothing was sent after the fault.
    StoreFault,
    /// The table generation is used up; nothing was sent.
    GenerationUsedUp,
}

impl SyncOutcome {
    /// The outcome of the sync that answered `done`, or `None` when no sync ran (a spaced or busy hello).
    #[must_use]
    pub fn of(done: &Result<Reconciled, JobFailure>) -> Option<Self> {
        match done {
            Ok(Reconciled::Sent { answer, .. }) => Some(match answer {
                Answer::Accepted => Self::Accepted,
                Answer::Refused(reason) => Self::Refused(*reason),
                Answer::Unreachable => Self::Unreachable,
            }),
            Ok(Reconciled::Notice { notice, .. }) => Some(Self::Notice(*notice)),
            Ok(Reconciled::Spaced | Reconciled::Busy) => None,
            Err(failure) => Some(match failure.cause {
                Cause::GenerationUsedUp => Self::GenerationUsedUp,
                // A sync fails only by its store or its table generation; the causes of a job do not come from a sync, and a
                // failure the package host's own side made is shown as a fault of that side, never as accepted.
                _ => Self::StoreFault,
            }),
        }
    }
}

/// The last sync: when it ended (by the package host's clock) and what it came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LastSync {
    /// When the sync ended.
    pub at: SystemTime,
    /// What it came to.
    pub outcome: SyncOutcome,
}

/// What the journal of withdraws held after the last drain.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Withdraws {
    /// Entries left in the journal (sent but not answered, and the stale ones).
    pub pending: usize,
    /// Of them, entries older than the stale bound: never sent again, shown to the person as notices.
    pub stale: usize,
}

impl Withdraws {
    /// What `drained` left in the journal.
    #[must_use]
    pub const fn left_by(drained: &Drained) -> Self {
        Self {
            pending: drained.waiting + drained.stale.len(),
            stale: drained.stale.len(),
        }
    }
}

/// The snapshot the service shows on its health line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Health {
    /// The last sync, or `None` when no sync ran since the package host started.
    pub last_sync: Option<LastSync>,
    /// What the journal held after the last drain (a sync drains first, so it is known at the time of the last sync too).
    pub withdraws: Withdraws,
}

/// The ONE place of the health snapshot (it lives in the [`JobLock`](crate::JobLock), so every process of the same store shares it).
#[derive(Debug, Default)]
pub struct HealthBoard {
    health: Mutex<Health>,
}

impl HealthBoard {
    /// The snapshot now.
    #[must_use]
    pub fn read(&self) -> Health {
        *self.health.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A sync ended at `at` with `outcome`: it replaces the last one.
    pub(crate) fn sync_ended(&self, at: SystemTime, outcome: SyncOutcome) {
        let mut health = self.health.lock().unwrap_or_else(PoisonError::into_inner);
        health.last_sync = Some(LastSync { at, outcome });
    }

    /// A drain left `withdraws` in the journal.
    pub(crate) fn journal_drained(&self, withdraws: Withdraws) {
        let mut health = self.health.lock().unwrap_or_else(PoisonError::into_inner);
        health.withdraws = withdraws;
    }
}

/// The port the service reads the health of the push through (to render it on its health line).
pub trait HealthLine {
    /// The snapshot now.
    fn health(&self) -> Health;
}
