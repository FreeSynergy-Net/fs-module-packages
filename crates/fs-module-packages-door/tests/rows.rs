//! The rows of `packages.workflow-ready` through the connector's REAL serve loop with the REAL door client as its checker: each row is
//! kept by the real handler and turns red for its mutant.
//!
//! Pattern: Test (conformance rows over one real connection, run over the real subject and over the mutants).
#![cfg(unix)]

mod support;

use fs_connection_local_contract::Acting;
use fs_module_packages_programs::Actor;

use support::mutants::{Mutant, Real, Subject};
use support::{Caller, WORKFLOW_HOST_SEAT, code, exchange, is_accepted, parents_made, ready, word};

/// A row returns the rules it saw broken; empty means the subject keeps it.
type Row = fn(&'static dyn Subject) -> Vec<&'static str>;

fn holds(row: Row) {
    assert_eq!(row(&Real), Vec::<&str>::new());
}

/// The mutant breaks the row; what it broke is printed, so the reason can be read (`--nocapture`).
fn red(row: Row, mutant: Mutant) {
    // the server thread of the rig needs the subject for the whole run
    let broken = row(Box::leak(Box::new(mutant)));
    eprintln!("{mutant:?} breaks: {broken:?}");
    assert_ne!(broken, Vec::<&str>::new(), "{mutant:?}");
}

/// Another module's machine seat and a person are both `not-your-seat`, and nothing is synced.
fn wrong_seat_refused(subject: &'static dyn Subject) -> Vec<&'static str> {
    let mut broken = Vec::new();
    for caller in [Caller::Seat("other-host"), Caller::Person] {
        let seen = exchange(subject, caller, &[ready(&[])]);
        if code(seen.answers[0].as_ref()) != "not-your-seat" {
            broken.push(
                "a caller that is not the workflow host's seat is not refused as not-your-seat",
            );
        }
        if seen.syncs != 0 {
            broken.push("a refused caller made a sync");
        }
    }
    broken
}

/// The workflow host's own seat while the host's door client heard no epoch (writes stopped): `not-your-seat`, no sync.
fn writes_stopped_refused(subject: &'static dyn Subject) -> Vec<&'static str> {
    let seen = exchange(subject, Caller::Stopped(WORKFLOW_HOST_SEAT), &[ready(&[])]);
    let mut broken = Vec::new();
    if code(seen.answers[0].as_ref()) != "not-your-seat" {
        broken.push("the workflow host's seat is not refused while writes are stopped");
    }
    if seen.syncs != 0 {
        broken.push("a call while writes are stopped made a sync");
    }
    broken
}

/// The workflow host's seat NAME acting as a person, as an AI actor or as a run (writes open): `not-your-seat`, no sync.
fn other_acting_refused(subject: &'static dyn Subject) -> Vec<&'static str> {
    let mut broken = Vec::new();
    let callers = [
        Caller::Acting(WORKFLOW_HOST_SEAT, Acting::Person),
        Caller::Acting(WORKFLOW_HOST_SEAT, Acting::Ai),
        Caller::Run(WORKFLOW_HOST_SEAT),
    ];
    for caller in callers {
        let seen = exchange(subject, caller, &[ready(&[])]);
        if code(seen.answers[0].as_ref()) != "not-your-seat" {
            broken.push("the workflow host's seat name with another acting is not refused");
        }
        if seen.syncs != 0 {
            broken.push("a call with another acting made a sync");
        }
    }
    broken
}

/// The word with a parameter, and another word of the module, are `bad-call`, and nothing is synced.
fn params_refused(subject: &'static dyn Subject) -> Vec<&'static str> {
    let bodies = [
        ready(&[("table-generation", "7")]),
        word("packages", "install", &[]),
    ];
    let seen = exchange(subject, Caller::Seat(WORKFLOW_HOST_SEAT), &bodies);
    let mut broken = Vec::new();
    if seen
        .answers
        .iter()
        .any(|answer| code(answer.as_ref()) != "bad-call")
    {
        broken.push("a call that is not the word without parameters is not refused as bad-call");
    }
    if seen.syncs != 0 {
        broken.push("a bad call made a sync");
    }
    broken
}

/// Two calls inside the hello spacing: both are accepted, only the first sends the table.
fn repeated_call_spaced(subject: &'static dyn Subject) -> Vec<&'static str> {
    let seen = exchange(
        subject,
        Caller::Seat(WORKFLOW_HOST_SEAT),
        &[ready(&[]), ready(&[])],
    );
    let mut broken = Vec::new();
    if !seen
        .answers
        .iter()
        .all(|answer| is_accepted(answer.as_ref()))
    {
        broken.push("a repeated call is not answered accepted");
    }
    if seen.syncs != 1 {
        broken.push("a repeated call inside the hello spacing sent the table again");
    }
    broken
}

/// The plain call of the workflow host's seat: answered `accepted` (text) after exactly one sync.
fn plain_answer(subject: &'static dyn Subject) -> Vec<&'static str> {
    let seen = exchange(subject, Caller::Seat(WORKFLOW_HOST_SEAT), &[ready(&[])]);
    let mut broken = Vec::new();
    if !is_accepted(seen.answers[0].as_ref()) {
        broken.push("the plain call is not answered with the text accepted");
    }
    if seen.syncs != 1 {
        broken.push("the plain call did not send the table once");
    }
    broken
}

#[test]
fn a_caller_that_is_not_the_workflow_host_seat_is_refused() {
    holds(wrong_seat_refused);
    red(wrong_seat_refused, Mutant::AnySeat);
}

#[test]
fn the_workflow_host_seat_is_refused_while_writes_are_stopped() {
    holds(writes_stopped_refused);
    red(writes_stopped_refused, Mutant::IgnoreWritesStopped);
}

#[test]
fn the_workflow_host_seat_name_with_another_acting_is_refused() {
    holds(other_acting_refused);
    red(other_acting_refused, Mutant::IgnoreActing);
}

#[test]
fn a_call_with_parameters_is_refused() {
    holds(params_refused);
    red(params_refused, Mutant::ParamsPass);
}

#[test]
fn a_repeated_call_inside_the_spacing_sends_nothing() {
    holds(repeated_call_spaced);
    red(repeated_call_spaced, Mutant::NoSpacing);
}

#[test]
fn the_plain_call_is_accepted_after_one_sync() {
    holds(plain_answer);
    red(plain_answer, Mutant::NoResync);
}

/// The parent of a job's call is made only from the call the door verified, and it keeps the KIND of the actor that started the chain:
/// a person's call is a person's, an AI actor's call and a machine's stay marked as an AI actor, and a run of an AI keeps its first
/// actor's mark. Not a free text anywhere: `ParentCall::of` takes only the sealed `VerifiedCall`, which a crate cannot implement over
/// a text (a compile-fail example in `fs-module-packages-programs` shows the forged parent refused by the compiler). The identity of the
/// parent is the door's own nonce of the call: never empty, and another connection has another one.
///
/// By hand (the mapping is the crate `fs-module-packages-programs`' `impl VerifiedCall for Verified`, which a test cannot swap): with
/// `Acting::Person => Actor::Person` replaced by `_ => Actor::Person` the AI row below turns red.
#[test]
fn a_parent_is_made_only_from_the_verified_call_and_keeps_the_kind_of_its_first_actor() {
    let one = |caller| {
        let made = parents_made(caller);
        assert_eq!(made.len(), 1, "one call, one parent");
        made.into_iter().next().unwrap()
    };
    let person = one(Caller::Person);
    assert_eq!(person.actor(), Actor::Person);
    let ai = one(Caller::Acting(WORKFLOW_HOST_SEAT, Acting::Ai));
    assert_eq!(ai.actor(), Actor::AiActor);
    let machine = one(Caller::Seat(WORKFLOW_HOST_SEAT));
    assert_eq!(machine.actor(), Actor::AiActor);
    let run = one(Caller::Run(WORKFLOW_HOST_SEAT));
    assert_eq!(
        run.actor(),
        Actor::Person,
        "a run keeps the mark of its first actor (a person)"
    );
    assert_ne!(person.call(), "");
    assert_ne!(
        person.call(),
        one(Caller::Person).call(),
        "a fresh stamp, a fresh identity"
    );
}
