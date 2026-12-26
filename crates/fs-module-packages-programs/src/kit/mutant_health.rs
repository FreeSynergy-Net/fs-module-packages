//! The broken ways of writing the health board: short paths that break exactly one rule of the health of the push.
//!
//! Pattern: Test Double (mutant) - each function is a real process with one rule of the board broken; none of them is a process
//! to use.
use crate::ports::Ports;
use crate::sync::{release, sync_held};
use crate::{Installed, Installer, JobFailure, Owner, ParentCall, Reconciled, SyncOutcome};

/// Which rule of the board the sync after a start breaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Record {
    /// The board keeps the first sync it saw and ignores every later one.
    KeepFirst,
    /// A failed sync (the store, the table generation) is written as accepted.
    FaultAsAccepted,
    /// A table generation that is used up is written as a fault of the store.
    UsedUpAsFault,
}

/// An install job whose release runs the sync a busy hello asked and drops its outcome.
///
/// # Errors
/// The job failed.
pub fn job_dropping_outcome(
    ports: Ports<'_>,
    owner: &Owner,
    parent: ParentCall,
) -> Result<Installed, JobFailure> {
    let lock = ports.store.lock();
    let held = lock.hold();
    let done = Installer::new(ports).install_held(owner, parent);
    drop(held);
    while lock.take_sync() {
        let Ok(again) = lock.try_hold() else {
            lock.ask_sync();
            break;
        };
        let _ = sync_held(ports);
        drop(again);
    }
    done
}

/// The sync after a start, written on the board with the rule of `record` broken.
///
/// # Errors
/// The store failed, or the table generation is used up.
pub fn reconcile(ports: Ports<'_>, record: Record) -> Result<Reconciled, JobFailure> {
    let lock = ports.store.lock();
    let held = lock.hold();
    let done = sync_held(ports);
    let outcome = match record {
        Record::KeepFirst if lock.health().read().last_sync.is_some() => None,
        Record::FaultAsAccepted if done.is_err() => Some(SyncOutcome::Accepted),
        Record::UsedUpAsFault if done.is_err() => Some(SyncOutcome::StoreFault),
        _ => SyncOutcome::of(&done),
    };
    if let Some(outcome) = outcome {
        lock.health().sync_ended(ports.clock.now(), outcome);
    }
    release(ports, held);
    done
}
