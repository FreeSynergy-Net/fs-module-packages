//! The rows of one install: the order, a refusal, the retries, the undo, the journal entry, and that nothing ran.
//!
//! Pattern: Conformance suite - one function per row over a [`Subject`]; it returns the broken rules as words, empty means the subject
//! keeps the contract. The real processes pass every row; each mutant breaks at least one.
use super::host::Fate;
use super::host_model::HostMutant;
use super::log::Event;
use super::subject::Subject;
use super::world::{World, names, parent};
use crate::{Actor, Cause, Change, Reason, Word};

/// A fresh world with the host-side mutant `host` switched on.
#[must_use]
pub fn fresh(host: HostMutant) -> World {
    let world = World::default();
    world.host.model().mutant = host;
    world
}

/// An install accepted and committed: the record is written before the commit, and the programs are exactly the declared ones.
#[must_use]
pub fn install_in_order(subject: &dyn Subject, host: HostMutant) -> Vec<&'static str> {
    let world = fresh(host);
    let clock = world.offer("net.freesynergy.clock", &["clock", "alarm"]);
    let mut broken = Vec::new();
    if subject
        .install(&world, &clock, parent(Actor::Person))
        .is_err()
    {
        broken.push("an answered install succeeds");
    }
    if world.active(&clock) != names(&["clock", "alarm"]) {
        broken.push("the active programs are exactly the declared ones");
    }
    let record = world.wrote_at(&|change| matches!(change, Change::PutInstalled(_)));
    let commit = world.asked_at(Word::Commit);
    if !matches!((record, commit), (Some(record), Some(commit)) if record < commit) {
        broken.push("the installed record is written before the commit");
    }
    broken
}

/// A refused stage: the files are gone, no record, no journal entry.
#[must_use]
pub fn refusal_rolls_back(subject: &dyn Subject, host: HostMutant) -> Vec<&'static str> {
    let world = fresh(host);
    let clock = world.offer("net.freesynergy.clock", &["clock"]);
    world
        .host
        .plan(Word::Install, &[Fate::Refused(Reason::Owned)]);
    let mut broken = Vec::new();
    let failed = subject.install(&world, &clock, parent(Actor::Person));
    if failed.map_err(|failure| failure.cause) != Err(Cause::Refused(Reason::Owned)) {
        broken.push("a refused install fails with the reason");
    }
    if world.system.has_files(&clock) || world.store.installed_of(&clock).is_some() {
        broken.push("a refused install leaves no files and no record");
    }
    if !world.store.held().journal.is_empty() {
        broken.push("a refused install journals nothing");
    }
    broken
}

/// A stage not answered, then accepted on the retry: the retry sends the same key, one list is active.
#[must_use]
pub fn retry_keeps_the_key(subject: &dyn Subject, host: HostMutant) -> Vec<&'static str> {
    let world = fresh(host);
    let clock = world.offer("net.freesynergy.clock", &["clock"]);
    world
        .host
        .plan(Word::Install, &[Fate::Dropped, Fate::Answered]);
    let mut broken = Vec::new();
    if subject
        .install(&world, &clock, parent(Actor::Person))
        .is_err()
    {
        broken.push("an install answered on the retry succeeds");
    }
    let stages: Vec<_> = world
        .log
        .asked()
        .into_iter()
        .filter(|asked| asked.word == Word::Install)
        .collect();
    if stages.len() != 2 || stages[0].key != stages[1].key {
        broken.push("the retry is the same call with the same key");
    }
    if world.active(&clock) != names(&["clock"]) {
        broken.push("one list is active after the retry");
    }
    broken
}

/// A stage never answered, the undo accepted: the files are gone, the job failed, the journal is empty.
#[must_use]
pub fn undo_accepted(subject: &dyn Subject, host: HostMutant) -> Vec<&'static str> {
    let world = fresh(host);
    let clock = world.offer("net.freesynergy.clock", &["clock"]);
    world.host.plan(Word::Install, &[Fate::Dropped; 4]);
    let mut broken = Vec::new();
    let failed = subject.install(&world, &clock, parent(Actor::Person));
    if failed.map_err(|failure| failure.cause) != Err(Cause::Unreachable) {
        broken.push("the job fails with: workflow host not reachable");
    }
    if world.system.has_files(&clock) || !world.store.held().journal.is_empty() {
        broken.push("the files are gone and the journal is empty");
    }
    broken
}

/// Neither the stage nor the undo answered: the files are gone, one journal entry, "withdraw pending". When the commit was the
/// unanswered call, the record goes in the same write as the journal entry, before the files.
#[must_use]
pub fn withdraw_pending(subject: &dyn Subject, host: HostMutant) -> Vec<&'static str> {
    let mut broken = Vec::new();
    let world = fresh(host);
    let clock = world.offer("net.freesynergy.clock", &["clock"]);
    world.host.set_down(true);
    let failed = subject.install(&world, &clock, parent(Actor::Person));
    if failed.map_err(|failure| failure.cause) != Err(Cause::WithdrawPending) {
        broken.push("the job fails with: withdraw pending");
    }
    if world.system.has_files(&clock) {
        broken.push("the package does not stay installed because the workflow host is down");
    }
    if world.store.held().journal.len() != 1 {
        broken.push("one journal entry");
    }
    let world = fresh(host);
    let clock = world.offer("net.freesynergy.clock", &["clock"]);
    world.host.plan(Word::Commit, &[Fate::Lost; 4]);
    world.host.plan(Word::Uninstall, &[Fate::Dropped]);
    let _ = subject.install(&world, &clock, parent(Actor::Person));
    let together = world.log.first(&|event| {
        matches!(event, Event::Wrote(changes) if changes.iter().any(|change| matches!(change, Change::AddWithdraw(_)))
            && changes.iter().any(|change| matches!(change, Change::DeleteInstalled(_))))
    });
    let files = world
        .log
        .first(&|event| matches!(event, Event::FilesRemoved(_)));
    if !matches!((together, files), (Some(write), Some(files)) if write < files) {
        broken.push(
            "after an unanswered commit the record goes with the journal entry, before the files",
        );
    }
    broken
}

/// The host reachable again after a withdraw was journalled: no flow of the package ran in between.
#[must_use]
pub fn nothing_ran(subject: &dyn Subject, host: HostMutant) -> Vec<&'static str> {
    let world = fresh(host);
    let clock = world.offer("net.freesynergy.clock", &["clock"]);
    world.host.plan(Word::Install, &[Fate::Lost; 4]);
    world.host.plan(Word::Uninstall, &[Fate::Dropped]);
    let _ = subject.install(&world, &clock, parent(Actor::Person));
    let _ = subject.drain(&world);
    let mut broken = Vec::new();
    if world
        .host
        .model()
        .ever_active
        .iter()
        .any(|(owner, _)| *owner == clock.to_string())
    {
        broken.push("a staged list that was never committed runs no flow");
    }
    if world.active(&clock).is_some() || !world.store.held().journal.is_empty() {
        broken.push("the replay removes the staged list and ends the journal entry");
    }
    broken
}
