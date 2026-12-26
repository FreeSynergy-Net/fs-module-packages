//! The sync of the whole table under the held lock, and the release of the lock that runs a sync a hello asked meanwhile.
//!
//! Pattern: Transaction Script (the steps of one sync) and the release side of the [`JobLock`](crate::JobLock) monitor. Every holder
//! of the lock (a job, a drain, a sync) releases it through [`release`]: a hello that found the lock busy left the flag "a sync is
//! asked", and the releaser runs that sync, so the hello is answered after the job and never waits for it.
use std::sync::MutexGuard;

use crate::journal::Journal;
use crate::page::pages;
use crate::ports::Ports;
use crate::reconcile::{Notice, Reconciled, table};
use crate::{Answer, CallContext, Change, JobFailure};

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

/// Release the lock `held`, then run every sync a hello asked while it was held. When another holder took the lock in between,
/// the flag is set again for that holder. The outcome of such a sync is not kept: a notice or a failed page comes again with the
/// next start or hello.
pub(crate) fn release(ports: Ports<'_>, held: MutexGuard<'_, ()>) {
    drop(held);
    let lock = ports.store.lock();
    while lock.take_sync() {
        let Ok(again) = lock.try_hold() else {
            lock.ask_sync();
            return;
        };
        let _ = sync_held(ports);
        drop(again);
    }
}
