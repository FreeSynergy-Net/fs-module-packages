//! A random source that counts.
//!
//! Pattern: Test Double (fake) - key 1, 2, 3 ... so a row can name the key it expects; never a source for a real host.
use std::sync::atomic::{AtomicU64, Ordering};

use crate::KeyMaker;

/// Keys 1, 2, 3 ... in their 16-byte form.
#[derive(Debug, Default)]
pub struct CountingKeys(AtomicU64);

impl KeyMaker for CountingKeys {
    fn fresh(&self) -> [u8; 16] {
        let next = self.0.fetch_add(1, Ordering::SeqCst) + 1;
        u128::from(next).to_be_bytes()
    }
}
