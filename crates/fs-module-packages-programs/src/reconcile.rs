//! The reconcile of the whole table: the guarantee that even a lost journal ends in the right state.
//!
//! Pattern: Builder (of the full [`SyncTable`]) inside a small Process Manager. After the package host's start and after a hello
//! of the workflow host, under the ONE lock of jobs and syncs: drain the journal, raise the table generation, and send `sync` with
//! every installed owner that owns programs at the generation the store holds for it, with the module's own seat stamp (no job is
//! behind it), in pages and in order; a page that is refused or not answered stops the sync (the state is unknown, and the next
//! start or hello sends it again). One sync answers one hello at most, and two syncs that answer hellos are at least the hello spacing apart, so a host
//! that says hello in a loop cannot flood.
use std::sync::Mutex;
use std::time::SystemTime;

use crate::journal::{Drained, Journal};
use crate::page::pages;
use crate::ports::Ports;
use crate::{Answer, CallContext, Cause, Change, JobFailure, JobStore, SyncEntry, SyncTable};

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
    /// A hello inside the hello spacing of the last sync: nothing was sent.
    Spaced,
}

/// The reconcile of one package host.
pub struct Reconcile<'a> {
    ports: Ports<'a>,
    last: Mutex<Option<SystemTime>>,
}

impl<'a> Reconcile<'a> {
    /// The reconcile behind `ports`.
    #[must_use]
    pub const fn new(ports: Ports<'a>) -> Self {
        Self {
            ports,
            last: Mutex::new(None),
        }
    }

    /// The package host started: drain and sync.
    ///
    /// # Errors
    /// The store could not be read or written, or the table generation is used up.
    pub fn on_start(&self) -> Result<Reconciled, JobFailure> {
        self.run()
    }

    /// The workflow host said hello: drain and sync, unless the last sync is younger than the hello spacing.
    ///
    /// # Errors
    /// The store could not be read or written, or the table generation is used up.
    pub fn on_hello(&self) -> Result<Reconciled, JobFailure> {
        let last = *self
            .last
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let now = self.ports.clock.now();
        let spaced = last.is_some_and(|last| {
            now.duration_since(last)
                .map_or(true, |since| since < self.ports.bounds.hello_spacing())
        });
        if spaced {
            return Ok(Reconciled::Spaced);
        }
        self.run()
    }

    fn run(&self) -> Result<Reconciled, JobFailure> {
        let store = self.ports.store;
        let _held = store.lock().hold();
        let journal = Journal::new(self.ports).drain_held()?;
        let table = table(store)?;
        let pages = pages(&table, &self.ports.bounds)
            .map_err(|_| JobFailure::because(Cause::TableTooLarge))?;
        store.write(&[Change::TableGeneration(table.table_generation)])?;
        let mut answer = Answer::Accepted;
        let mut sent = 0;
        for page in &pages {
            answer = self.ports.host.sync(&CallContext::ModuleSeat, page);
            sent = page.page;
            if answer != Answer::Accepted {
                break;
            }
        }
        *self
            .last
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(self.ports.clock.now());
        Ok(Reconciled::Sent {
            journal,
            answer,
            sent: (sent, pages.last().map_or(0, |page| page.pages)),
        })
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
