//! The workflow host as the package host sees it: its four seat-only words.
//!
//! Pattern: Port (the transport, the stamp and the door permit are the adapter's, never this crate's). Every word carries the
//! owner (kind and package), its [`Generation`] and the job's [`TableGeneration`], stage and commit also the job's [`JobKey`]; the sync carries the full table in
//! pages. Install only STAGES a list; the commit makes it active after the package host has written its record, so no flow runs
//! before the record exists.
use crate::{Answer, CallContext, Generation, JobKey, Owner, ProgramsCall, TableGeneration};

/// The generation and key of one job: what makes two calls "the same attempt" (an uninstall carries the generation only: the
/// generation already makes a repeat idempotent), and the table generation of the job.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attempt {
    /// The generation the job raised for the package.
    pub generation: Generation,
    /// The key of the job, the same for every retry.
    pub key: JobKey,
    /// The table generation the job raised: the host refuses a later-arriving sync below the highest table generation it has
    /// seen from ANY word, so a late old sync cannot remove what a newer job installed.
    pub table_generation: TableGeneration,
}

/// One package of a sync: set active at its generation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncEntry {
    /// The generation the package host holds for the package.
    pub generation: Generation,
    /// The owner (kind and package) and its programs.
    pub programs: ProgramsCall,
}

/// The FULL set of installed packages that own programs: the workflow host replaces its whole table by it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncTable {
    /// The table generation of the package host's store, raised for this sync.
    pub table_generation: TableGeneration,
    /// Every installed package that owns programs; a package not named is removed there.
    pub packages: Vec<SyncEntry>,
}

/// One page of a sync: the host stages the pages of one table generation and replaces its table only when the last one arrived.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncPage {
    /// The table generation of the whole sync.
    pub table_generation: TableGeneration,
    /// The place of this page, counted from 1.
    pub page: u32,
    /// How many pages the sync has.
    pub pages: u32,
    /// The packages of this page.
    pub packages: Vec<SyncEntry>,
}

/// The four seat-only words of the workflow host for the package host (no person and no AI actor calls them directly).
pub trait WorkflowHost {
    /// `workflow.install {kind, package, generation, key, table-generation, programs}`: STAGES the list (not active), replacing an earlier staged
    /// list of the package; the same key again is accepted with no change.
    fn stage(&self, context: &CallContext, programs: &ProgramsCall, attempt: Attempt) -> Answer;

    /// `workflow.commit {kind, package, generation, key, table-generation}`: makes the staged list of exactly that generation and key active.
    fn commit(&self, context: &CallContext, owner: &Owner, attempt: Attempt) -> Answer;

    /// `workflow.uninstall {kind, package, generation, table-generation}`: removes the staged and the active list when the generation is not lower than
    /// the one the host holds; an unknown owner is accepted.
    fn uninstall(
        &self,
        context: &CallContext,
        owner: &Owner,
        generation: Generation,
        table_generation: TableGeneration,
    ) -> Answer;

    /// `workflow.sync {table-generation, page, pages, packages}`: one page of the full set; when the last page arrived, every package
    /// not named on any page is removed there.
    fn sync(&self, context: &CallContext, page: &SyncPage) -> Answer;
}
