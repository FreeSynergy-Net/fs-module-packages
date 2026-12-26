//! The ports one process of the push works with, and the steps every job shares.
//!
//! Pattern: Parameter Object (the ports and the bounds travel together) with the two shared steps of a job: the first write (raise
//! the generations, make the key, write the job record) and the asking of one word with retries inside the time box.
use std::time::SystemTime;

use crate::{
    Answer, Attempt, Bounds, Cause, Change, Clock, JobFailure, JobKey, JobKind, JobRecord,
    JobStore, KeyMaker, Owner, SystemInstall, WorkflowHost,
};

/// The ports of the push.
#[derive(Clone, Copy)]
pub struct Ports<'a> {
    /// The workflow host.
    pub host: &'a dyn WorkflowHost,
    /// The package host's store of the push.
    pub store: &'a dyn JobStore,
    /// The system install and removal.
    pub system: &'a dyn SystemInstall,
    /// The random source of the keys.
    pub keys: &'a dyn KeyMaker,
    /// The time.
    pub clock: &'a dyn Clock,
    /// The bounds of the data.
    pub bounds: Bounds,
}

impl Ports<'_> {
    /// The first step of a job: the changes that raise the generation of `owner` and the table generation and write the job
    /// record with a fresh key. The caller adds its own changes and writes them in ONE write.
    ///
    /// # Errors
    /// The store could not be read, or a counter is used up.
    pub(crate) fn begin(
        &self,
        owner: &Owner,
        kind: JobKind,
    ) -> Result<(JobRecord, Vec<Change>), JobFailure> {
        let used_up = || JobFailure::because(Cause::GenerationUsedUp);
        let generation = self.store.generation(owner)?.raised().ok_or_else(used_up)?;
        let table = self
            .store
            .table_generation()?
            .raised()
            .ok_or_else(used_up)?;
        let record = JobRecord {
            owner: owner.clone(),
            kind,
            generation,
            key: JobKey::from_bytes(self.keys.fresh()),
            table_generation: table,
            started: self.clock.now(),
        };
        let changes = vec![
            Change::Generation(owner.clone(), generation),
            Change::TableGeneration(table),
            Change::PutJob(record.clone()),
        ];
        Ok((record, changes))
    }

    /// Ask one word; an `Unreachable` answer is asked again, the SAME call, up to the retry count and while the time box of the
    /// job that `started` is open.
    pub(crate) fn ask(&self, started: SystemTime, call: &dyn Fn() -> Answer) -> Answer {
        let mut answer = call();
        let mut retries = 0;
        while answer == Answer::Unreachable
            && retries < self.bounds.retries()
            && self.within_time_box(started)
        {
            retries += 1;
            answer = call();
        }
        answer
    }

    fn within_time_box(&self, started: SystemTime) -> bool {
        self.clock
            .now()
            .duration_since(started)
            .map_or(true, |spent| spent < self.bounds.job_time_box())
    }
}

/// The attempt of a job record.
pub(crate) const fn attempt_of(record: &JobRecord) -> Attempt {
    Attempt {
        generation: record.generation,
        key: record.key,
        table_generation: record.table_generation,
    }
}
