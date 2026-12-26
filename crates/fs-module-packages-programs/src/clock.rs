//! The time of the package host.
//!
//! Pattern: Port (the system clock is the host's adapter; the kit has a clock that moves only when a row moves it, so no row sleeps).

use std::time::SystemTime;

/// The present time.
pub trait Clock {
    /// Now.
    fn now(&self) -> SystemTime;
}
