//! The rows of a removal, of a package without programs, of the catalog check, of the origin stamp and of the seat.
//!
//! Pattern: Conformance suite (as [`rows_install`](super::rows_install)).
use super::host::Fate;
use super::host_model::HostMutant;
use super::log::Event;
use super::rows_install::fresh;
use super::subject::Subject;
use super::world::parent;
use crate::{Actor, CallContext, Cause, Reason, Word};

/// An uninstall: the word before the files; a refusal or no answer keeps the package installed.
#[must_use]
pub fn word_before_files(subject: &dyn Subject, host: HostMutant) -> Vec<&'static str> {
    let world = fresh(host);
    let clock = world.offer("net.freesynergy.clock", &["clock"]);
    let _ = subject.install(&world, &clock, parent(Actor::Person));
    let mut broken = Vec::new();
    world
        .host
        .plan(Word::Uninstall, &[Fate::Refused(Reason::Bound)]);
    let refused = subject
        .uninstall(&world, &clock, parent(Actor::Person))
        .is_err();
    world.host.plan(Word::Uninstall, &[Fate::Dropped; 4]);
    let unanswered = subject
        .uninstall(&world, &clock, parent(Actor::Person))
        .is_err();
    if !refused
        || !unanswered
        || !world.system.has_files(&clock)
        || world.store.installed_of(&clock).is_none()
    {
        broken.push("a refused or unanswered uninstall fails and keeps the package installed");
    }
    let removed = subject
        .uninstall(&world, &clock, parent(Actor::Person))
        .is_ok();
    let words_asked = world.log.asked().len();
    let files = world
        .log
        .first(&|event| matches!(event, Event::FilesRemoved(_)));
    let last_word = world
        .log
        .events()
        .iter()
        .rposition(|event| matches!(event, Event::Asked(_)));
    if !removed
        || words_asked == 0
        || !matches!((last_word, files), (Some(asked), Some(files)) if asked < files)
    {
        broken.push("an answered uninstall sends the word before the files go");
    }
    broken
}

/// A package without programs makes no call, neither at the install nor at the removal.
#[must_use]
pub fn no_programs_no_call(subject: &dyn Subject, host: HostMutant) -> Vec<&'static str> {
    let world = fresh(host);
    let fonts = world.offer("net.freesynergy.fonts", &[]);
    let installed = subject
        .install(&world, &fonts, parent(Actor::Person))
        .is_ok();
    let removed = subject
        .uninstall(&world, &fonts, parent(Actor::Person))
        .is_ok();
    let mut broken = Vec::new();
    if !installed || !removed || world.system.has_files(&fonts) {
        broken.push("a package without programs installs and goes");
    }
    if !world.log.asked().is_empty() {
        broken.push("a package without programs makes no call");
    }
    broken
}

/// The adapter refuses to start when a word is missing from the catalog of the installed host.
#[must_use]
pub fn catalog_has_every_word(subject: &dyn Subject, _host: HostMutant) -> Vec<&'static str> {
    let all: Vec<&str> = Word::ALL.iter().map(|word| word.name()).collect();
    let mut broken = Vec::new();
    if subject.catalog(&all).is_err() {
        broken.push("a catalog with every word lets the adapter start");
    }
    for missing in Word::ALL {
        let without: Vec<&str> = all
            .iter()
            .copied()
            .filter(|name| *name != missing.name())
            .collect();
        if subject.catalog(&without) != Err(missing) {
            broken.push("a catalog without one word stops the adapter and names the word");
        }
    }
    if subject.catalog(&[]).is_ok() {
        broken.push("an unreadable catalog (no names) stops the adapter");
    }
    broken
}

/// An install started by an AI actor reaches the host with a run stamp whose parent is the AI actor's call.
#[must_use]
pub fn origin_stays_marked(subject: &dyn Subject, host: HostMutant) -> Vec<&'static str> {
    let world = fresh(host);
    let clock = world.offer("net.freesynergy.clock", &["clock"]);
    let _ = subject.install(&world, &clock, parent(Actor::AiActor));
    let asked = world.log.asked();
    let marked = CallContext::InsideJob {
        parent: parent(Actor::AiActor),
    };
    let mut broken = Vec::new();
    if asked.is_empty() || asked.iter().any(|asked| asked.context != marked) {
        broken.push("every call of a job of an AI actor carries the run stamp of that call");
    }
    broken
}

/// A door refusal of the seat: an install ends as a roll-back with no journal entry and no retry; an uninstall keeps the package
/// installed with "removal waits".
#[must_use]
pub fn seat_refusal_is_definite(subject: &dyn Subject, host: HostMutant) -> Vec<&'static str> {
    let world = fresh(host);
    let clock = world.offer("net.freesynergy.clock", &["clock"]);
    world.host.refuse_seat(true);
    let failed = subject.install(&world, &clock, parent(Actor::Person));
    let mut broken = Vec::new();
    if failed.map_err(|failure| failure.cause) != Err(Cause::Refused(Reason::NotYourSeat)) {
        broken.push("a refused seat ends the install as a refusal");
    }
    if world.log.asked().len() != 1
        || !world.store.held().journal.is_empty()
        || world.system.has_files(&clock)
    {
        broken.push("a refused seat is not asked again, journals nothing and leaves no files");
    }
    let world = fresh(host);
    let clock = world.offer("net.freesynergy.clock", &["clock"]);
    let _ = subject.install(&world, &clock, parent(Actor::Person));
    world.host.refuse_seat(true);
    let failed = subject.uninstall(&world, &clock, parent(Actor::Person));
    if failed.map_err(|failure| failure.cause) != Err(Cause::RemovalWaits)
        || !world.system.has_files(&clock)
    {
        broken.push("a refused seat keeps the package installed with: removal waits");
    }
    broken
}
