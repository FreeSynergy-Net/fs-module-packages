//! One timeline of everything the pretended ports saw, so a row can check the ORDER across them.
//!
//! Pattern: Test Double (spy).
use std::sync::{Arc, Mutex};

use crate::{CallContext, Change, Generation, JobKey, TableGeneration, Word};

/// One thing that happened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// One store write, with all its changes.
    Wrote(Vec<Change>),
    /// The system installed the files of an owner (its text: kind and package).
    FilesInstalled(String),
    /// The system removed the files of an owner.
    FilesRemoved(String),
    /// A word reached the workflow host (or tried to).
    Asked(Asked),
}

/// One word as the workflow host saw it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    /// The word.
    pub word: Word,
    /// Its origin marker.
    pub context: CallContext,
    /// The owner (kind and package as text); empty for a sync.
    pub owner: String,
    /// The generation of the word (none for a sync).
    pub generation: Option<Generation>,
    /// The key of the word (none for a sync).
    pub key: Option<JobKey>,
    /// The table generation the word carried.
    pub table: Option<TableGeneration>,
    /// The page of a sync, and how many pages it has.
    pub page: Option<(u32, u32)>,
    /// The programs of a stage, or the owners of a sync.
    pub names: Vec<String>,
    /// The ONE lock of jobs and syncs was held while the word was asked.
    pub lock_held: bool,
}

/// The shared timeline.
#[derive(Clone, Debug, Default)]
pub struct Log(Arc<Mutex<Vec<Event>>>);

impl Log {
    /// Write down `event`.
    ///
    /// # Panics
    /// When a row poisoned the log.
    pub fn push(&self, event: Event) {
        self.0.lock().expect("the log of the row").push(event);
    }

    /// Everything so far.
    ///
    /// # Panics
    /// When a row poisoned the log.
    #[must_use]
    pub fn events(&self) -> Vec<Event> {
        self.0.lock().expect("the log of the row").clone()
    }

    /// The words asked so far.
    #[must_use]
    pub fn asked(&self) -> Vec<Asked> {
        self.events()
            .into_iter()
            .filter_map(|event| match event {
                Event::Asked(asked) => Some(asked),
                _ => None,
            })
            .collect()
    }

    /// The place of the first event that `is` picks, if any.
    #[must_use]
    pub fn first(&self, is: &dyn Fn(&Event) -> bool) -> Option<usize> {
        self.events().iter().position(is)
    }
}
