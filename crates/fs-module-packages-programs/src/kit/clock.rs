//! A clock that moves only when it is moved.
//!
//! Pattern: Test Double (fake) - no row sleeps; the pretended workflow host moves it by the call bound for every call it leaves
//! unanswered, and a row moves it to age a journal entry.
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use crate::Clock;

/// The clock of a row; it starts at a fixed moment.
#[derive(Debug)]
pub struct StepClock(Mutex<SystemTime>);

impl Default for StepClock {
    fn default() -> Self {
        Self(Mutex::new(
            SystemTime::UNIX_EPOCH + Duration::from_hours(500_000),
        ))
    }
}

impl StepClock {
    /// Move the clock forward by `by`.
    ///
    /// # Panics
    /// When a row poisoned the clock.
    pub fn advance(&self, by: Duration) {
        let mut now = self.0.lock().expect("the clock of the row");
        *now += by;
    }
}

impl StepClock {
    /// Move the clock BACK by `by` (a clock that is set back by a person or by time sync).
    ///
    /// # Panics
    /// When a row poisoned the clock.
    pub fn set_back(&self, by: Duration) {
        let mut now = self.0.lock().expect("the clock of the row");
        *now -= by;
    }
}

impl Clock for StepClock {
    fn now(&self) -> SystemTime {
        *self.0.lock().expect("the clock of the row")
    }
}
