//! Pattern: Repository (in memory) – the job table: one row per install call, in the order they came. The store is a FAKE of the
//! kind sheet's table (`package-table`): it lives and dies with the process.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

/// How far a job is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// The install runs.
    Running,
    /// The package was placed.
    Done,
    /// Only a plan was written (the person signed it); the helper that installs from it has not reported, so nothing is installed
    /// yet.
    Planned,
    /// The install ended with this code word.
    Refused(&'static str),
}

/// One install call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job {
    /// The offer that was asked for.
    pub offer: String,
    /// How far it is.
    pub state: State,
}

/// The most jobs the table keeps: past it the oldest job that is not running is forgotten, and when all of them run no job starts.
pub const MAX_JOBS: usize = 1024;

#[derive(Default)]
struct Table {
    next: usize,
    rows: BTreeMap<usize, Job>,
}

/// The table of jobs, bounded by [`MAX_JOBS`].
#[derive(Default)]
pub struct Jobs {
    table: Mutex<Table>,
}

impl Jobs {
    /// Starts a job for `offer` and returns its number; `None` while a job of the same offer still runs (one install of a package at a
    /// time: the own-files object does not guard two writes of one package) or while the table is full of running jobs.
    pub fn start(&self, offer: &str) -> Option<usize> {
        let mut table = self.table.lock().unwrap_or_else(PoisonError::into_inner);
        if table
            .rows
            .values()
            .any(|job| job.offer == offer && job.state == State::Running)
        {
            return None;
        }
        if table.rows.len() >= MAX_JOBS {
            let oldest = table
                .rows
                .iter()
                .find(|(_, job)| job.state != State::Running)
                .map(|(number, _)| *number)?;
            table.rows.remove(&oldest);
        }
        let number = table.next;
        table.next += 1;
        table.rows.insert(
            number,
            Job {
                offer: offer.to_owned(),
                state: State::Running,
            },
        );
        Some(number)
    }

    /// Ends a job (one that was forgotten meanwhile stays forgotten).
    pub fn end(&self, number: usize, state: State) {
        let mut table = self.table.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(job) = table.rows.get_mut(&number) {
            job.state = state;
        }
    }

    /// All jobs kept, oldest first.
    #[must_use]
    pub fn all(&self) -> Vec<Job> {
        self.table
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .rows
            .values()
            .cloned()
            .collect()
    }
}
