//! The reconcile of the whole table: the guarantee that even a lost journal ends in the right state.
//!
//! Pattern: Builder (of the full [`SyncTable`]) inside a small Process Manager. After the package host's start and after a hello
//! of the workflow host, under the ONE lock of jobs and syncs: drain the journal, raise the table generation, and send `sync` with
//! every installed owner that owns programs at the generation the store holds for it, with the module's own seat stamp (no job is
//! behind it), in pages and in order; a page that is refused or not answered stops the sync (the state is unknown, and the next
//! start or hello sends it again). A table that needs more pages than the bounds allow sends nothing and is a [`Notice`] for the
//! person. One sync answers one hello at most, and two syncs that answer hellos are at least the hello spacing apart (checked and
//! set in one step), so a host that says hello in a loop cannot flood.
//!
//! A job holds the lock across the system install, which can wait minutes for a password; the lock is NOT narrowed (a sync between
//! the install and the record would race with the job). So a hello does not wait for it: it is answered [`Reconciled::Busy`], and
//! the job runs the sync when it releases the lock. Every sync writes its outcome on the health board, which the service reads
//! through [`Reconcile::health`] (the port [`HealthLine`](crate::HealthLine)).
use crate::ports::Ports;
use crate::sync::{release, synced};
use crate::{
    Answer, Cause, Drained, Health, HealthLine, JobFailure, JobStore, SyncEntry, SyncTable,
};

/// Something the person is shown about the sync.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Notice {
    /// The table needs more pages than the bounds allow: NO sync was sent (a cut table would remove the rest). `capacity` is the
    /// most the bounds can hold (packages per page times pages; long lines fill a page sooner).
    TooManyPages {
        /// The installed packages that own programs.
        packages: usize,
        /// The packages per page times the pages of one sync.
        capacity: usize,
    },
}

/// What one reconcile did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reconciled {
    /// The journal was drained and the pages sent in order until one was not accepted.
    Sent {
        /// What the drain did.
        journal: Drained,
        /// The answer to the last page sent (`Accepted` when every page was).
        answer: Answer,
        /// The pages sent, and how many the sync has.
        sent: (u32, u32),
    },
    /// The journal was drained, and no sync was sent for the reason the notice gives.
    Notice {
        /// What the drain did.
        journal: Drained,
        /// What the person is shown.
        notice: Notice,
    },
    /// A hello inside the hello spacing of the last sync that answered one: nothing was sent and nothing is queued.
    Spaced,
    /// busy: a job holds the lock; the sync follows when the job ends (nothing was sent now).
    Busy,
}

/// The reconcile of one package host (the spacing and the flag of an asked sync live in the store's lock, so every reconcile of
/// the same store shares them).
pub struct Reconcile<'a> {
    ports: Ports<'a>,
}

impl<'a> Reconcile<'a> {
    /// The reconcile behind `ports`.
    #[must_use]
    pub const fn new(ports: Ports<'a>) -> Self {
        Self { ports }
    }

    /// The package host started: drain and sync (it waits for the lock: at the start no job runs yet).
    ///
    /// # Errors
    /// The store could not be read or written, or the table generation is used up.
    pub fn on_start(&self) -> Result<Reconciled, JobFailure> {
        let held = self.ports.store.lock().hold();
        let done = synced(self.ports);
        release(self.ports, held);
        done
    }

    /// The workflow host said hello: drain and sync, unless a sync answered a hello within the spacing ([`Reconciled::Spaced`]),
    /// or a job holds the lock now ([`Reconciled::Busy`]: the job sends the sync when it ends). Never waits for a job.
    ///
    /// # Errors
    /// The store could not be read or written, or the table generation is used up.
    pub fn on_hello(&self) -> Result<Reconciled, JobFailure> {
        let lock = self.ports.store.lock();
        let now = self.ports.clock.now();
        if !lock.claim_hello(now, self.ports.bounds.hello_spacing()) {
            return Ok(Reconciled::Spaced);
        }
        lock.ask_sync();
        let Ok(held) = lock.try_hold() else {
            return Ok(Reconciled::Busy);
        };
        let _ = lock.take_sync();
        let done = synced(self.ports);
        release(self.ports, held);
        done
    }

    /// The health of the push now: what the last sync came to (a deferred one too) and what the journal holds.
    #[must_use]
    pub fn health(&self) -> Health {
        self.ports.store.lock().health().read()
    }
}

impl HealthLine for Reconcile<'_> {
    fn health(&self) -> Health {
        Reconcile::health(self)
    }
}

/// The full table of `store` with a raised table generation (not yet written).
///
/// # Errors
/// The store could not be read, or the table generation is used up.
pub fn table(store: &dyn JobStore) -> Result<SyncTable, JobFailure> {
    let table_generation = store
        .table_generation()?
        .raised()
        .ok_or_else(|| JobFailure::because(Cause::GenerationUsedUp))?;
    let mut packages = Vec::new();
    for record in store.installed()? {
        if let Some(programs) = record.programs {
            let generation = store.generation(&record.owner)?;
            packages.push(SyncEntry {
                generation,
                programs,
            });
        }
    }
    Ok(SyncTable {
        table_generation,
        packages,
    })
}
