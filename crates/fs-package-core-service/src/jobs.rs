//! Pattern: Repository (in memory) – the job table: one row per install call, in the order they came. The store is a FAKE of the
//! kind sheet's table (`package-table`): it lives and dies with the process.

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

/// The table of jobs.
#[derive(Default)]
pub struct Jobs {
    rows: Mutex<Vec<Job>>,
}

impl Jobs {
    /// Starts a job for `offer` and returns its number; `None` while a job of the same offer still runs (one install of a package at a
    /// time: the own-files object does not guard two writes of one package).
    pub fn start(&self, offer: &str) -> Option<usize> {
        let mut rows = self.rows.lock().unwrap_or_else(PoisonError::into_inner);
        if rows
            .iter()
            .any(|job| job.offer == offer && job.state == State::Running)
        {
            return None;
        }
        rows.push(Job {
            offer: offer.to_owned(),
            state: State::Running,
        });
        Some(rows.len() - 1)
    }

    /// Ends a job.
    pub fn end(&self, number: usize, state: State) {
        let mut rows = self.rows.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(job) = rows.get_mut(number) {
            job.state = state;
        }
    }

    /// All jobs so far.
    #[must_use]
    pub fn all(&self) -> Vec<Job> {
        self.rows
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}
