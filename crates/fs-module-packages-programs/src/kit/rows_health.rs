//! The rows of the health of the push: the sync a job sends for a busy hello is shown, a later sync replaces an earlier one with
//! its own time, a fault of the store is shown as a fault, and a used-up table generation is shown as that.
//!
//! Pattern: Conformance suite (as [`rows_install`](super::rows_install)), with two threads where a job holds the lock.
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use super::host::Fate;
use super::host_model::HostMutant;
use super::pause::PausingSystem;
use super::rows_install::fresh;
use super::subject::{Real, Subject};
use super::world::{World, parent};
use crate::{
    Actor, Health, Ports, Reason, Reconcile, Reconciled, SyncOutcome, TableGeneration, Word,
};

fn health(world: &World) -> Health {
    Reconcile::new(world.ports()).health()
}

fn outcome(world: &World) -> Option<SyncOutcome> {
    health(world).last_sync.map(|last| last.outcome)
}

/// A hello while a job waits in the system install is answered busy; the job ends and sends the sync, which the workflow host
/// refuses as stale: nobody waits for that sync, and its outcome is on the health board.
#[must_use]
pub fn deferred_outcome_shown(subject: &dyn Subject, host: HostMutant) -> Vec<&'static str> {
    let world = fresh(host);
    let clock = world.offer("net.freesynergy.clock", &["clock"]);
    world.host.plan(Word::Sync, &[Fate::Refused(Reason::Stale)]);
    let (inside, inside_seen) = mpsc::channel();
    let (go_on, go) = mpsc::channel();
    let (world, clock) = (&world, &clock);
    let answer = thread::scope(|scope| {
        let job = scope.spawn(move || {
            let system = PausingSystem {
                inner: &world.system,
                inside,
                go,
            };
            let ports = Ports {
                system: &system,
                ..world.ports()
            };
            subject.job(ports, clock, parent(Actor::Person))
        });
        let _ = inside_seen.recv();
        let answer = Real.hello(world.ports());
        let _ = go_on.send(());
        let _ = job.join();
        answer
    });
    let mut broken = Vec::new();
    if answer != Ok(Reconciled::Busy) || world.asked_at(Word::Sync).is_none() {
        broken.push("the hello is busy and the job sends its sync when it ends");
    }
    if outcome(world) != Some(SyncOutcome::Refused(Reason::Stale)) {
        broken.push("the outcome of the sync the job sent is on the health board");
    }
    broken
}

/// A sync refused as stale, then a later sync accepted: the board shows the later one, at its own later time.
#[must_use]
pub fn later_sync_overwrites(subject: &dyn Subject, host: HostMutant) -> Vec<&'static str> {
    let world = fresh(host);
    let clock = world.offer("net.freesynergy.clock", &["clock"]);
    let _ = Real.install(&world, &clock, parent(Actor::Person));
    world.host.plan(Word::Sync, &[Fate::Refused(Reason::Stale)]);
    let _ = subject.reconcile(&world);
    let first = health(&world).last_sync;
    world.clock.advance(Duration::from_secs(1));
    let _ = subject.reconcile(&world);
    let later = health(&world).last_sync;
    let mut broken = Vec::new();
    if first.map(|last| last.outcome) != Some(SyncOutcome::Refused(Reason::Stale)) {
        broken.push("a refused sync is shown as refused");
    }
    if later.map(|last| last.outcome) != Some(SyncOutcome::Accepted) {
        broken.push("a later accepted sync replaces the earlier failure");
    }
    if later.map(|last| last.at) <= first.map(|last| last.at) {
        broken.push("the time of the last sync moves with the later sync");
    }
    broken
}

/// The installed records cannot be read: the sync fails, sends no page, and the board shows a store fault, never accepted.
#[must_use]
pub fn fault_is_shown(subject: &dyn Subject, host: HostMutant) -> Vec<&'static str> {
    let world = fresh(host);
    let clock = world.offer("net.freesynergy.clock", &["clock"]);
    let _ = Real.install(&world, &clock, parent(Actor::Person));
    world.store.fail_reads(true);
    let done = subject.reconcile(&world);
    let mut broken = Vec::new();
    if done.is_ok() || world.asked_at(Word::Sync).is_some() {
        broken.push("a sync that cannot read the store fails and sends no page");
    }
    if outcome(&world) != Some(SyncOutcome::StoreFault) {
        broken.push("a fault of the store is shown as a store fault, not as accepted");
    }
    broken
}

/// The table generation is used up (the counter cannot be raised): the sync fails, sends no page, and the board shows
/// `GenerationUsedUp`, neither accepted nor a fault of the store.
#[must_use]
pub fn used_up_is_shown(subject: &dyn Subject, host: HostMutant) -> Vec<&'static str> {
    let world = fresh(host);
    let clock = world.offer("net.freesynergy.clock", &["clock"]);
    let _ = Real.install(&world, &clock, parent(Actor::Person));
    world.store.held().table = TableGeneration::stored(u64::MAX);
    let done = subject.reconcile(&world);
    let mut broken = Vec::new();
    if done.is_ok() || world.asked_at(Word::Sync).is_some() {
        broken.push("a sync whose table generation is used up fails and sends no page");
    }
    if outcome(&world) != Some(SyncOutcome::GenerationUsedUp) {
        broken.push("a used-up table generation is shown as generation used up, not as a fault of the store");
    }
    broken
}
