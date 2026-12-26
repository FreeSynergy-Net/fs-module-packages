//! The rows of the busy lock and of the bounds of a sync: a hello during a job never waits and its sync follows the job exactly
//! once, of two hellos at the same moment exactly one sends a sync, and a table over the capacity sends nothing.
//!
//! Pattern: Conformance suite (as [`rows_install`](super::rows_install)), with two threads where the rule is about the same moment.
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use super::host_model::HostMutant;
use super::pause::{GateClock, PausingSystem};
use super::rows_install::fresh;
use super::subject::Subject;
use super::world::{World, owner, parent, programs};
use crate::{
    Actor, Change, Drained, Generation, InstalledRecord, Installer, JobStore, Notice, Ports,
    ProgramsCall, Reconciled, Word,
};

fn syncs(world: &World) -> usize {
    let asked = world.log.asked();
    asked
        .iter()
        .filter(|asked| asked.word == Word::Sync)
        .count()
}

/// A hello while a job waits in the system install is answered busy at once and sends nothing; when the job ends exactly one sync
/// follows, after the job's commit.
#[must_use]
pub fn hello_during_a_job(subject: &dyn Subject, host: HostMutant) -> Vec<&'static str> {
    let world = fresh(host);
    let clock = world.offer("net.freesynergy.clock", &["clock"]);
    let (inside, inside_seen) = mpsc::channel();
    let (go_on, go) = mpsc::channel();
    let (world, clock) = (&world, &clock);
    let (answer, during) = thread::scope(|scope| {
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
            Installer::new(ports).install(clock, parent(Actor::Person))
        });
        let _ = inside_seen.recv();
        let answer = subject.hello(world.ports());
        let during = syncs(world);
        let _ = go_on.send(());
        let _ = job.join();
        (answer, during)
    });
    let mut broken = Vec::new();
    if answer != Ok(Reconciled::Busy) {
        broken.push("a hello during a job is answered busy and does not wait for the job");
    }
    if during != 0 {
        broken.push("no sync is sent while the job holds the lock");
    }
    let commit = world.asked_at(Word::Commit);
    let sync = world.asked_at(Word::Sync);
    if syncs(world) != 1 || sync.is_none() || sync < commit {
        broken.push("exactly one sync follows when the job ends");
    }
    broken
}

/// Two hellos at the same moment (two threads reading the time together): exactly one sends the sync, the other is spaced and
/// leaves nothing asked.
#[must_use]
pub fn two_hellos_at_once(subject: &dyn Subject, host: HostMutant) -> Vec<&'static str> {
    let world = fresh(host);
    let clock = world.offer("net.freesynergy.clock", &["clock"]);
    let _ = Subject::install(&super::subject::Real, &world, &clock, parent(Actor::Person));
    let gate = GateClock::new(world.clock.as_ref());
    let (world_ref, gate) = (&world, &gate);
    let answers: Vec<_> = thread::scope(|scope| {
        let hellos: Vec<_> = (0..2)
            .map(|_| {
                scope.spawn(move || {
                    let ports = Ports {
                        clock: gate,
                        ..world_ref.ports()
                    };
                    subject.hello(ports)
                })
            })
            .collect();
        hellos.into_iter().map(|hello| hello.join().ok()).collect()
    });
    let sent = answers
        .iter()
        .filter(|answer| matches!(answer, Some(Ok(Reconciled::Sent { .. }))))
        .count();
    let spaced = answers
        .iter()
        .filter(|answer| matches!(answer, Some(Ok(Reconciled::Spaced))))
        .count();
    let mut broken = Vec::new();
    if sent != 1 || spaced != 1 || syncs(&world) != 1 || world.store.lock().sync_is_asked() {
        broken.push("of two hellos at the same moment exactly one sends the sync");
    }
    broken
}

/// A table of one package more than the capacity of a sync: no page is sent (a cut table would remove the rest at the workflow
/// host), and the outcome is the notice with the count and the capacity.
///
/// # Panics
/// When a made-up package or program name is refused.
#[must_use]
pub fn over_the_capacity(subject: &dyn Subject, host: HostMutant) -> Vec<&'static str> {
    let world = fresh(host);
    let capacity = world.bounds.capacity();
    let records: Vec<Change> = (0..=capacity)
        .map(|at| {
            let owner = owner(&format!("net.freesynergy.p{at:05}"));
            let call = ProgramsCall::new(owner.clone(), programs(&[&format!("p{at:05}")]));
            Change::PutInstalled(InstalledRecord {
                owner,
                generation: Generation::stored(1),
                programs: Some(call.expect("a call of one program")),
            })
        })
        .collect();
    let _ = world.store.write(&records);
    let outcome = subject.reconcile(&world);
    let notice = Reconciled::Notice {
        journal: Drained::default(),
        notice: Notice::TooManyPages {
            packages: capacity + 1,
            capacity,
        },
    };
    let mut broken = Vec::new();
    if outcome != Ok(notice) {
        broken.push("a table over the capacity is the notice with its count and the capacity");
    }
    if syncs(&world) != 0 {
        broken.push("a table over the capacity sends no page");
    }
    broken
}

/// The clock goes back after a hello's sync: the next hello is NOT blocked (an old slot says nothing about the new time) and takes
/// the slot at the new time, so a third hello right after it is spaced again.
#[must_use]
pub fn clock_back_does_not_block(subject: &dyn Subject, host: HostMutant) -> Vec<&'static str> {
    let world = fresh(host);
    let first = subject.hello(world.ports());
    world.clock.set_back(Duration::from_secs(3600));
    let after_back = subject.hello(world.ports());
    let right_after = subject.hello(world.ports());
    let mut broken = Vec::new();
    if !matches!(first, Ok(Reconciled::Sent { .. })) {
        broken.push("the first hello sends the sync");
    }
    if !matches!(after_back, Ok(Reconciled::Sent { .. })) {
        broken.push("a hello after the clock went back is blocked");
    }
    if right_after != Ok(Reconciled::Spaced) {
        broken.push("the hello after the clock went back takes the slot at the new time");
    }
    broken
}
