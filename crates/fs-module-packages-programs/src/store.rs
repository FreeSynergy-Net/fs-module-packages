//! The package host's own store of the push: generations, job records, installed records, the journal of withdraws.
//!
//! Pattern: Port (Repository with ONE atomic write of a list of changes, so "record deleted + journal entry" and "a new install
//! supersedes a lower pending withdraw" are each one write) and a lock ([`JobLock`]) shared by every job and every sync, so the two
//! never overlap. Every key is the owner (kind and package). The store lives in the package host until the object host can hold it.
use std::sync::{Mutex, MutexGuard, TryLockError};
use std::time::SystemTime;

use crate::{Generation, JobKey, Owner, ProgramsCall, TableGeneration};

/// What a job does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobKind {
    /// Install (or update) a package.
    Install,
    /// Remove a package.
    Uninstall,
}

/// The record of a running job, written in the same write that raises the generation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobRecord {
    /// The owner the job touches.
    pub owner: Owner,
    /// What the job does.
    pub kind: JobKind,
    /// The generation and key of the job.
    pub generation: Generation,
    /// The key of the job, sent with every retry.
    pub key: JobKey,
    /// The table generation the job raised, sent with every word of the job.
    pub table_generation: TableGeneration,
    /// When the job started.
    pub started: SystemTime,
}

/// The record of an installed package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledRecord {
    /// The owner.
    pub owner: Owner,
    /// The generation of the job that installed it.
    pub generation: Generation,
    /// Its programs, or `None` when it owns none (it is then not named in a sync).
    pub programs: Option<ProgramsCall>,
}

/// One pending withdraw: an uninstall that could not be told to the workflow host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Withdraw {
    /// The owner whose lists must go.
    pub owner: Owner,
    /// The generation of the job that journalled it.
    pub generation: Generation,
    /// When it was journalled.
    pub journalled: SystemTime,
}

/// One change of a store write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// The generation of an owner.
    Generation(Owner, Generation),
    /// The table generation.
    TableGeneration(TableGeneration),
    /// Write a job record (one per owner).
    PutJob(JobRecord),
    /// The job of an owner ended.
    DeleteJob(Owner),
    /// Write an installed record (one per owner).
    PutInstalled(InstalledRecord),
    /// The owner is no longer installed.
    DeleteInstalled(Owner),
    /// Journal a withdraw.
    AddWithdraw(Withdraw),
    /// A withdraw was answered (the owner and the generation name it).
    DeleteWithdraw(Owner, Generation),
    /// A new install job supersedes every pending withdraw of the owner below this generation.
    SupersedeWithdraws(Owner, Generation),
}

/// The store could not be read or written; nothing of the write happened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreFault(pub String);

/// The ONE lock of jobs and syncs.
#[derive(Debug, Default)]
pub struct JobLock(Mutex<()>);

impl JobLock {
    /// Wait for the lock and hold it until the guard is dropped (a poisoned lock is still a lock: the store write is atomic).
    pub fn hold(&self) -> MutexGuard<'_, ()> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Someone holds the lock now (for the rows and the adapter's health line).
    #[must_use]
    pub fn is_held(&self) -> bool {
        matches!(self.0.try_lock(), Err(TryLockError::WouldBlock))
    }
}

/// The store of the push.
pub trait JobStore {
    /// The lock every job and every sync takes.
    fn lock(&self) -> &JobLock;

    /// The generation of `owner` ([`Generation::NONE`] when the store never saw it).
    ///
    /// # Errors
    /// [`StoreFault`].
    fn generation(&self, owner: &Owner) -> Result<Generation, StoreFault>;

    /// The table generation.
    ///
    /// # Errors
    /// [`StoreFault`].
    fn table_generation(&self) -> Result<TableGeneration, StoreFault>;

    /// Every installed record.
    ///
    /// # Errors
    /// [`StoreFault`].
    fn installed(&self) -> Result<Vec<InstalledRecord>, StoreFault>;

    /// Every pending withdraw, oldest first.
    ///
    /// # Errors
    /// [`StoreFault`].
    fn journal(&self) -> Result<Vec<Withdraw>, StoreFault>;

    /// Apply all `changes` at once, or none.
    ///
    /// # Errors
    /// [`StoreFault`]: nothing was written.
    fn write(&self, changes: &[Change]) -> Result<(), StoreFault>;
}
