//! The store of the push in memory.
//!
//! Pattern: Test Double (fake) - a [`JobStore`] over maps keyed by the owner's text; every write is applied whole under one mutex and
//! written to the timeline as ONE event, so a row can see what went together. A row can make the reading of the installed records
//! fail.
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};

use super::log::{Event, Log};
use crate::{
    Change, Generation, InstalledRecord, JobLock, JobRecord, JobStore, Owner, StoreFault,
    TableGeneration, Withdraw,
};

/// What the store holds.
#[derive(Debug, Default)]
pub struct Held {
    /// The generation of every owner the store saw.
    pub generations: BTreeMap<String, Generation>,
    /// The table generation.
    pub table: TableGeneration,
    /// The running jobs.
    pub jobs: BTreeMap<String, JobRecord>,
    /// The installed records.
    pub installed: BTreeMap<String, InstalledRecord>,
    /// The pending withdraws, oldest first.
    pub journal: Vec<Withdraw>,
}

/// A store in memory.
#[derive(Debug, Default)]
pub struct MemoryStore {
    lock: JobLock,
    held: Mutex<Held>,
    log: Log,
    failing: AtomicBool,
}

impl MemoryStore {
    /// An empty store that writes to `log`.
    #[must_use]
    pub fn new(log: Log) -> Self {
        Self {
            lock: JobLock::default(),
            held: Mutex::new(Held::default()),
            log,
            failing: AtomicBool::new(false),
        }
    }

    /// What the store holds now.
    ///
    /// # Panics
    /// When a row poisoned the store.
    pub fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().expect("the store of the row")
    }

    /// The reading of the installed records fails from now on (a broken disk), or works again.
    pub fn fail_reads(&self, failing: bool) {
        self.failing.store(failing, Ordering::SeqCst);
    }

    /// The installed record of `owner`.
    #[must_use]
    pub fn installed_of(&self, owner: &Owner) -> Option<InstalledRecord> {
        self.held().installed.get(&owner.to_string()).cloned()
    }
}

fn apply(held: &mut Held, change: &Change) {
    match change {
        Change::Generation(owner, generation) => {
            held.generations.insert(owner.to_string(), *generation);
        }
        Change::TableGeneration(table) => held.table = *table,
        Change::PutJob(record) => {
            held.jobs.insert(record.owner.to_string(), record.clone());
        }
        Change::DeleteJob(owner) => {
            held.jobs.remove(&owner.to_string());
        }
        Change::PutInstalled(record) => {
            held.installed
                .insert(record.owner.to_string(), record.clone());
        }
        Change::DeleteInstalled(owner) => {
            held.installed.remove(&owner.to_string());
        }
        Change::AddWithdraw(withdraw) => held.journal.push(withdraw.clone()),
        Change::DeleteWithdraw(owner, generation) => held
            .journal
            .retain(|entry| !(entry.owner == *owner && entry.generation == *generation)),
        Change::SupersedeWithdraws(owner, below) => held
            .journal
            .retain(|entry| !(entry.owner == *owner && entry.generation < *below)),
    }
}

impl JobStore for MemoryStore {
    fn lock(&self) -> &JobLock {
        &self.lock
    }

    fn generation(&self, owner: &Owner) -> Result<Generation, StoreFault> {
        Ok(self
            .held()
            .generations
            .get(&owner.to_string())
            .copied()
            .unwrap_or(Generation::NONE))
    }

    fn table_generation(&self) -> Result<TableGeneration, StoreFault> {
        Ok(self.held().table)
    }

    fn installed(&self) -> Result<Vec<InstalledRecord>, StoreFault> {
        if self.failing.load(Ordering::SeqCst) {
            return Err(StoreFault(
                "the installed records cannot be read".to_owned(),
            ));
        }
        Ok(self.held().installed.values().cloned().collect())
    }

    fn journal(&self) -> Result<Vec<Withdraw>, StoreFault> {
        Ok(self.held().journal.clone())
    }

    fn write(&self, changes: &[Change]) -> Result<(), StoreFault> {
        let mut held = self.held();
        for change in changes {
            apply(&mut held, change);
        }
        drop(held);
        self.log.push(Event::Wrote(changes.to_vec()));
        Ok(())
    }
}
