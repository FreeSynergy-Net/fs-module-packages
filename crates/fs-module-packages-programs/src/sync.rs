//! The sync of the whole table under the held lock, and the release of the lock that runs a sync a hello asked meanwhile.
//!
//! Pattern: Transaction Script (the steps of one sync) and the release side of the [`JobLock`](crate::JobLock) monitor. Every holder
//! of the lock (a job, a drain, a sync) releases it through [`release`]: a hello that found the lock busy left the flag "a sync is
//! asked", and the releaser runs that sync, so the hello is answered after the job and never waits for it. Every sync, that one
//! too, writes its outcome on the [`HealthBoard`](crate::HealthBoard) ([`synced`]).
use std::sync::MutexGuard;

use crate::journal::Journal;
use crate::page::pages;
use crate::ports::Ports;
use crate::reconcile::{Notice, Reconciled, table};
use crate::{Answer, CallContext, Change, JobFailure, SyncOutcome};

/// Drain the journal, then send the full table in pages, in order, stopping at a page that is not accepted. A table that needs
/// more pages than the bounds allow sends NOTHING (a cut table would remove the rest at the workflow host): it is a notice. The
/// caller holds the lock.
///
/// # Errors
/// The store could not be read or written, or the table generation is used up.
pub(crate) fn sync_held(ports: Ports<'_>) -> Result<Reconciled, JobFailure> {
    let store = ports.store;
    let journal = Journal::new(ports).drain_held()?;
    let table = table(store)?;
    let Ok(pages) = pages(&table, &ports.bounds) else {
        let notice = Notice::TooManyPages {
            packages: table.packages.len(),
            capacity: ports.bounds.capacity(),
        };
        return Ok(Reconciled::Notice { journal, notice });
    };
    store.write(&[Change::TableGeneration(table.table_generation)])?;
    let mut answer = Answer::Accepted;
    let mut sent = 0;
    for page in &pages {
        answer = ports.host.sync(&CallContext::ModuleSeat, page);
        sent = page.page;
        if answer != Answer::Accepted {
            break;
        }
    }
    Ok(Reconciled::Sent {
        journal,
        answer,
        sent: (sent, pages.last().map_or(0, |page| page.pages)),
    })
}

/// [`sync_held`], and its outcome written on the health board with the time it ended. The caller holds the lock.
///
/// # Errors
/// As [`sync_held`] (the fault is on the board too).
pub(crate) fn synced(ports: Ports<'_>) -> Result<Reconciled, JobFailure> {
    let done = sync_held(ports);
    if let Some(outcome) = SyncOutcome::of(&done) {
        ports
            .store
            .lock()
            .health()
            .sync_ended(ports.clock.now(), outcome);
    }
    done
}

/// Release the lock `held`, then run every sync a hello asked while it was held. When another holder took the lock in between,
/// the flag is set again for that holder. Nobody waits for such a sync: its outcome goes to the health board, and a notice or a
/// failed page comes again with the next start or hello.
pub(crate) fn release(ports: Ports<'_>, held: MutexGuard<'_, ()>) {
    drop(held);
    let lock = ports.store.lock();
    while lock.take_sync() {
        let Ok(again) = lock.try_hold() else {
            lock.ask_sync();
            return;
        };
        let _ = synced(ports);
        drop(again);
    }
}
