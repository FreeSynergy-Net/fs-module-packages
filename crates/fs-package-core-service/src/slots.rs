//! Pattern: Guard (counting) – [`Slots`], the most connections the service serves at once: one thread per connection is bounded, a
//! connection past the bound is closed at once and never served.
//!
//! # Guarantees
//! 1. At most `max` [`Slot`]s are alive at once; a slot is given back when it is dropped, also when its thread panics.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The connections served at once by default.
pub const MAX_CONNECTIONS: usize = 64;

/// The counter of the live connections.
#[derive(Clone, Debug)]
pub struct Slots {
    live: Arc<AtomicUsize>,
    max: usize,
}

/// One live connection: given back when dropped.
#[derive(Debug)]
pub struct Slot {
    live: Arc<AtomicUsize>,
}

impl Slots {
    /// A counter that gives out at most `max` slots.
    #[must_use]
    pub fn new(max: usize) -> Self {
        Self {
            live: Arc::new(AtomicUsize::new(0)),
            max,
        }
    }

    /// A slot, or `None` when `max` are alive.
    #[must_use]
    pub fn take(&self) -> Option<Slot> {
        let mut seen = self.live.load(Ordering::SeqCst);
        loop {
            if seen >= self.max {
                return None;
            }
            match self
                .live
                .compare_exchange(seen, seen + 1, Ordering::SeqCst, Ordering::SeqCst)
            {
                Ok(_) => {
                    return Some(Slot {
                        live: Arc::clone(&self.live),
                    });
                }
                Err(now) => seen = now,
            }
        }
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.live.fetch_sub(1, Ordering::SeqCst);
    }
}
