//! Pattern: Port (adapter side) – the module's stage: checked bytes wait here, bounded, and only as long as
//! somebody holds the guard [`Held`].

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use fs_core_os::Staged;
use fs_core_value::Digest;

use crate::{Reason, Stop};

/// How much may wait at once. Data: a profile may name other numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShelfLimits {
    /// Most files.
    pub files: usize,
    /// Most bytes of all files together.
    pub bytes: u64,
}

impl Default for ShelfLimits {
    fn default() -> Self {
        Self {
            files: 16,
            bytes: 1024 * 1024 * 1024,
        }
    }
}

type Waiting = Mutex<HashMap<Digest, Arc<Staged>>>;

/// The stage of this module. A clone is the same shelf (one is handed to each object that may use the bytes).
#[derive(Debug, Clone, Default)]
pub struct Shelf {
    waiting: Arc<Waiting>,
    limits: ShelfLimits,
}

/// The one entry of one confirmation on the [`Shelf`]. Dropping it withdraws the bytes and takes them off the shelf.
#[derive(Debug)]
#[must_use = "dropping the guard takes the bytes off the shelf at once"]
pub struct Held {
    waiting: Arc<Waiting>,
    staged: Arc<Staged>,
}

fn lock(waiting: &Waiting) -> MutexGuard<'_, HashMap<Digest, Arc<Staged>>> {
    // Every change is one insert or remove: the map is whole even after a panic elsewhere.
    waiting.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shelf {
    /// An empty shelf with these limits.
    #[must_use]
    pub fn new(limits: ShelfLimits) -> Self {
        Self {
            waiting: Arc::default(),
            limits,
        }
    }

    /// Only the confirm step puts bytes here.
    pub(crate) fn put(&self, staged: Arc<Staged>) -> Result<Held, Stop> {
        let mut waiting = lock(&self.waiting);
        let digest = Digest::from_bytes(*staged.digest());
        // One guard per hash: two would take each other's bytes away.
        if waiting.contains_key(&digest) {
            return Err(Reason::new("already-staged"));
        }
        let used: u64 = waiting.values().map(|s| s.bytes().len() as u64).sum();
        let after = used.saturating_add(staged.bytes().len() as u64);
        if waiting.len() >= self.limits.files || after > self.limits.bytes {
            return Err(Reason::new("stage-full"));
        }
        waiting.insert(digest, staged.clone());
        Ok(Held {
            waiting: self.waiting.clone(),
            staged,
        })
    }
}

impl Shelf {
    /// The bytes waiting under `digest`, unless they were withdrawn.
    #[must_use]
    pub fn staged(&self, digest: &Digest) -> Option<Arc<Staged>> {
        lock(&self.waiting)
            .get(digest)
            .filter(|s| !s.withdrawn())
            .cloned()
    }
}

impl Held {
    /// The person cancelled: whoever works with the bytes is told to stop, and nobody gets them any more.
    pub fn cancel(&self) {
        self.staged.withdraw();
    }

    /// The checked bytes with their signer: only a file that passed signature and hash is ever on the shelf.
    #[must_use]
    pub fn staged(&self) -> &Staged {
        &self.staged
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        self.staged.withdraw();
        lock(&self.waiting).remove(&Digest::from_bytes(*self.staged.digest()));
    }
}
