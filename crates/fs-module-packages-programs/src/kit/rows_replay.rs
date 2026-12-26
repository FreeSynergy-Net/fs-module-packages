//! The rows of the journal and the generation: an old attempt never undoes a newer one, a new install supersedes and drains first,
//! and a full sync removes what the package host no longer has.
//!
//! Pattern: Conformance suite (as [`rows_install`](super::rows_install)).
use super::host::Fate;
use super::host_model::HostMutant;
use super::rows_install::fresh;
use super::subject::Subject;
use super::world::{names, parent};
use crate::{
    Actor, Answer, Attempt, CallContext, Change, Generation, JobKey, ProgramsCall, Reason,
    TableGeneration, Withdraw, Word, WorkflowHost,
};

/// An old withdraw replayed after a newer install: the new programs stay; a delayed retry of an old install is `Refused(Stale)`.
#[must_use]
pub fn old_attempts_lose(subject: &dyn Subject, host: HostMutant) -> Vec<&'static str> {
    let world = fresh(host);
    let clock = world.offer("net.freesynergy.clock", &["clock"]);
    let _ = subject.install(&world, &clock, parent(Actor::Person));
    let _ = subject.install(&world, &clock, parent(Actor::Person));
    let old = Generation::NONE.raised().unwrap_or_default();
    let journalled = crate::Clock::now(world.clock.as_ref());
    let entry = Withdraw {
        owner: clock.clone(),
        generation: old,
        journalled,
    };
    let _ = crate::JobStore::write(world.store.as_ref(), &[Change::AddWithdraw(entry)]);
    let _ = subject.drain(&world);
    let mut broken = Vec::new();
    if world.active(&clock) != names(&["clock"]) {
        broken.push("an old withdraw replayed after a newer install leaves the new programs");
    }
    if !world.store.held().journal.is_empty() {
        broken.push("an old withdraw refused as stale is deleted");
    }
    let call = ProgramsCall::new(clock.clone(), super::world::programs(&["alarm"]));
    let attempt = Attempt {
        generation: old,
        key: JobKey::from_bytes([0; 16]),
        table_generation: TableGeneration::NONE,
    };
    let late = call.map(|call| world.host.stage(&CallContext::ModuleSeat, &call, attempt));
    if late != Ok(Answer::Refused(Reason::Stale)) || world.active(&clock) != names(&["clock"]) {
        broken.push("a delayed retry of an old install is refused as stale and the new list stays");
    }
    broken
}

/// A new install job deletes a pending lower withdraw in the same write as its job record.
#[must_use]
pub fn install_supersedes(subject: &dyn Subject, host: HostMutant) -> Vec<&'static str> {
    let world = fresh(host);
    let clock = world.offer("net.freesynergy.clock", &["clock"]);
    world.host.set_down(true);
    let _ = subject.install(&world, &clock, parent(Actor::Person));
    world.host.set_down(false);
    world.host.plan(Word::Uninstall, &[Fate::Dropped]);
    let mut broken = Vec::new();
    if subject
        .install(&world, &clock, parent(Actor::Person))
        .is_err()
    {
        broken.push("the new install succeeds while the old withdraw is not answered");
    }
    let supersede = world
        .wrote_all(&|change| matches!(change, Change::SupersedeWithdraws(..)))
        .pop();
    let new_job = world
        .wrote_all(&|change| matches!(change, Change::PutJob(_)))
        .pop();
    if supersede.is_none() || supersede != new_job {
        broken.push("the lower withdraw is superseded in the write of the new job record");
    }
    if !world.store.held().journal.is_empty() {
        broken.push("no lower withdraw is left after a new install");
    }
    broken
}

/// While a withdraw is pending, a new install drains the journal before its stage.
#[must_use]
pub fn install_drains_first(subject: &dyn Subject, host: HostMutant) -> Vec<&'static str> {
    let world = fresh(host);
    let clock = world.offer("net.freesynergy.clock", &["clock"]);
    world.host.set_down(true);
    let _ = subject.install(&world, &clock, parent(Actor::Person));
    world.host.set_down(false);
    let _ = subject.install(&world, &clock, parent(Actor::Person));
    let asked = world.log.asked();
    let replay = asked.iter().position(|asked| {
        asked.word == Word::Uninstall && asked.context == CallContext::ModuleSeat
    });
    let stage = asked.iter().rposition(|asked| asked.word == Word::Install);
    let mut broken = Vec::new();
    if !matches!((replay, stage), (Some(replay), Some(stage)) if replay < stage) {
        broken.push("the pending withdraw is replayed (module seat) before the new stage");
    }
    broken
}

/// The journal lost, a restart, a hello: after the sync the programs of a package the package host no longer has are gone.
#[must_use]
pub fn sync_removes_the_rest(subject: &dyn Subject, host: HostMutant) -> Vec<&'static str> {
    let world = fresh(host);
    let clock = world.offer("net.freesynergy.clock", &["clock"]);
    let notes = world.offer("net.freesynergy.notes", &["notes"]);
    let _ = subject.install(&world, &clock, parent(Actor::Person));
    let _ = subject.install(&world, &notes, parent(Actor::Person));
    let _ = crate::JobStore::write(
        world.store.as_ref(),
        &[Change::DeleteInstalled(notes.clone())],
    );
    let _ = subject.reconcile(&world);
    let mut broken = Vec::new();
    if world.active(&notes).is_some() {
        broken.push("a package the package host no longer has loses its programs at the sync");
    }
    if world.active(&clock) != names(&["clock"]) {
        broken.push("an installed package keeps its programs at the sync");
    }
    broken
}
