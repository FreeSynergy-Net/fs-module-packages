//! The ONE lock of jobs and syncs, the spacing of the syncs that answer hellos, and the flag of a sync that waits for the job.
//!
//! Pattern: Monitor. A job holds the lock from its first write to its end, ACROSS the system install, which can wait minutes for a
//! password: a sync between the system install and the installed record would race with the job, so the lock is not narrowed.
//! Instead a caller that must not wait that long (a hello of the workflow host, a drain of the journal) asks [`JobLock::try_hold`]
//! and gets [`Busy`]; a hello leaves the flag "a sync is asked", and whoever releases the lock next runs that sync. The spacing of
//! the syncs that answer hellos is checked and set in ONE step ([`JobLock::claim_hello`]), so of two hellos at the same moment
//! exactly one passes. The lock also keeps the ONE [`HealthBoard`] of the push, so the sync a job sends for a busy hello has a
//! place for its outcome.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};
use std::time::{Duration, SystemTime};

use crate::HealthBoard;

/// Another job or sync holds the lock now; the caller did not wait.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Busy;

/// The ONE lock of jobs and syncs.
#[derive(Debug, Default)]
pub struct JobLock {
    jobs: Mutex<()>,
    last_hello_sync: Mutex<Option<SystemTime>>,
    sync_asked: AtomicBool,
    health: HealthBoard,
}

impl JobLock {
    /// Wait for the lock and hold it until the guard is dropped (a poisoned lock is still a lock: the store write is atomic).
    pub fn hold(&self) -> MutexGuard<'_, ()> {
        self.jobs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Hold the lock if nobody holds it now; never waits.
    ///
    /// # Errors
    /// [`Busy`]: a job or a sync holds it.
    pub fn try_hold(&self) -> Result<MutexGuard<'_, ()>, Busy> {
        match self.jobs.try_lock() {
            Ok(guard) => Ok(guard),
            Err(TryLockError::Poisoned(poisoned)) => Ok(poisoned.into_inner()),
            Err(TryLockError::WouldBlock) => Err(Busy),
        }
    }

    /// Someone holds the lock now (for the rows and the adapter's health line).
    #[must_use]
    pub fn is_held(&self) -> bool {
        matches!(self.jobs.try_lock(), Err(TryLockError::WouldBlock))
    }

    /// A hello at `now` may be answered with a sync: no sync answered a hello within `spacing` before it. Checked and set in ONE
    /// step: when this answers `true`, the slot is taken at `now`.
    pub fn claim_hello(&self, now: SystemTime, spacing: Duration) -> bool {
        let mut last = self
            .last_hello_sync
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        // A clock that went BACK (`now` before the last slot) is not "inside the spacing": the old slot says nothing about the new
        // time, so the hello passes and takes the slot at `now`.
        let spaced =
            last.is_some_and(|last| now.duration_since(last).is_ok_and(|since| since < spacing));
        if !spaced {
            *last = Some(now);
        }
        !spaced
    }

    /// When the last sync that answered a hello took its slot (for the rows and the health line; checking with it and then
    /// claiming is two steps: use [`JobLock::claim_hello`]).
    #[must_use]
    pub fn last_hello_sync(&self) -> Option<SystemTime> {
        *self
            .last_hello_sync
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// A sync is asked: whoever holds or next takes the lock runs it when it releases the lock.
    pub fn ask_sync(&self) {
        self.sync_asked.store(true, Ordering::SeqCst);
    }

    /// Take the flag "a sync is asked" (it is clear afterwards).
    pub fn take_sync(&self) -> bool {
        self.sync_asked.swap(false, Ordering::SeqCst)
    }

    /// A sync is asked and nobody has run it yet (for the rows).
    #[must_use]
    pub fn sync_is_asked(&self) -> bool {
        self.sync_asked.load(Ordering::SeqCst)
    }

    /// The ONE health board of the push (what the last sync came to, what the journal holds).
    #[must_use]
    pub const fn health(&self) -> &HealthBoard {
        &self.health
    }
}
