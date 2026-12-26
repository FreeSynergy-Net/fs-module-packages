//! The broken answers to a hello: short paths that break exactly one rule of the busy lock or of the spacing.
//!
//! Pattern: Test Double (mutant) - each function is [`Reconcile::on_hello`](crate::Reconcile::on_hello) with one rule broken; none
//! of them is a process to use.
use std::time::Duration;

use crate::ports::Ports;
use crate::sync::{release, sync_held};
use crate::{JobFailure, Reconciled};

/// A hello that WAITS for the lock of a running job (the job can hold it for minutes).
///
/// # Errors
/// The store failed.
pub fn waits(ports: Ports<'_>) -> Result<Reconciled, JobFailure> {
    let lock = ports.store.lock();
    if !lock.claim_hello(ports.clock.now(), ports.bounds.hello_spacing()) {
        return Ok(Reconciled::Spaced);
    }
    let held = lock.hold();
    let done = sync_held(ports);
    release(ports, held);
    done
}

/// A hello that finds the lock busy and leaves no flag, so the job never sends the sync.
///
/// # Errors
/// The store failed.
pub fn flag_lost(ports: Ports<'_>) -> Result<Reconciled, JobFailure> {
    let lock = ports.store.lock();
    if !lock.claim_hello(ports.clock.now(), ports.bounds.hello_spacing()) {
        return Ok(Reconciled::Spaced);
    }
    let Ok(held) = lock.try_hold() else {
        return Ok(Reconciled::Busy);
    };
    let done = sync_held(ports);
    release(ports, held);
    done
}

/// A hello that checks the spacing, and only later takes the slot: two hellos at the same moment both pass.
///
/// # Errors
/// The store failed.
pub fn spacing_apart(ports: Ports<'_>) -> Result<Reconciled, JobFailure> {
    let lock = ports.store.lock();
    let last = lock.last_hello_sync();
    let now = ports.clock.now();
    let spaced = last.is_some_and(|last| {
        now.duration_since(last)
            .map_or(true, |since| since < ports.bounds.hello_spacing())
    });
    if spaced {
        return Ok(Reconciled::Spaced);
    }
    let _ = lock.claim_hello(now, Duration::ZERO);
    lock.ask_sync();
    let Ok(held) = lock.try_hold() else {
        return Ok(Reconciled::Busy);
    };
    let _ = lock.take_sync();
    let done = sync_held(ports);
    release(ports, held);
    done
}

/// A hello whose spacing treats a clock that went back as inside the spacing (the old reading: it blocks every hello until the clock
/// passes the old slot).
///
/// # Errors
/// The store failed.
pub fn back_blocks(ports: Ports<'_>) -> Result<Reconciled, JobFailure> {
    let lock = ports.store.lock();
    let now = ports.clock.now();
    let spaced = lock.last_hello_sync().is_some_and(|last| {
        now.duration_since(last)
            .map_or(true, |since| since < ports.bounds.hello_spacing())
    });
    if spaced {
        return Ok(Reconciled::Spaced);
    }
    crate::Reconcile::new(ports).on_hello()
}
