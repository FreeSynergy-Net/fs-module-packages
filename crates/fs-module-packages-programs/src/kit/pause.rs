//! Two doubles that hold a row at one moment: a system install that waits (as one waiting for a password) and a clock whose first
//! two readings meet at a barrier.
//!
//! Pattern: Test Double (fake with a rendezvous) - [`PausingSystem`] says when it is inside the install and waits for the row's
//! word to go on (at most a bound, so a broken subject that waits for the job cannot hang the row); [`GateClock`] lets two threads
//! read the time only together, so two hellos are truly at the same moment.
use std::sync::Barrier;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, SystemTime};

use super::system::FakeSystem;
use crate::{Clock, Owner, ProgramsCall, SystemFault, SystemInstall};

/// The longest a [`PausingSystem`] waits for the row's word to go on.
pub const PAUSE_BOUND: Duration = Duration::from_secs(2);

/// A system install that tells `inside` when it has begun and waits for `go` (at most [`PAUSE_BOUND`]).
pub struct PausingSystem<'a> {
    /// The system that does the install.
    pub inner: &'a FakeSystem,
    /// Told once the install has begun.
    pub inside: Sender<()>,
    /// The word to go on.
    pub go: Receiver<()>,
}

impl SystemInstall for PausingSystem<'_> {
    fn install(&self, owner: &Owner) -> Result<Option<ProgramsCall>, SystemFault> {
        let _ = self.inside.send(());
        let _ = self.go.recv_timeout(PAUSE_BOUND);
        self.inner.install(owner)
    }

    fn remove(&self, owner: &Owner) -> Result<(), SystemFault> {
        self.inner.remove(owner)
    }
}

/// A clock whose first two readings wait for each other; later readings do not wait.
pub struct GateClock<'a> {
    inner: &'a (dyn Clock + Sync),
    gate: Barrier,
    waiting: AtomicU32,
}

impl<'a> GateClock<'a> {
    /// The time of `inner`, with a gate for the first two readings.
    #[must_use]
    pub fn new(inner: &'a (dyn Clock + Sync)) -> Self {
        Self {
            inner,
            gate: Barrier::new(2),
            waiting: AtomicU32::new(2),
        }
    }
}

impl Clock for GateClock<'_> {
    fn now(&self) -> SystemTime {
        let gated = self
            .waiting
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |left| {
                left.checked_sub(1)
            })
            .is_ok();
        if gated {
            self.gate.wait();
        }
        self.inner.now()
    }
}
