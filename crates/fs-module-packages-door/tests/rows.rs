//! The rows of `packages.workflow-ready` through the REAL `serve_host` and door client: each row is kept by the real handler and turns
//! red for its mutant.
//!
//! Pattern: Test (conformance rows over one real connection, run over the real subject and over the mutants).
#![cfg(unix)]

mod support;

use support::mutants::{Mutant, Real, Subject};
use support::{Caller, WORKFLOW_HOST_SEAT, code, exchange, is_accepted, ready, word};

/// A row returns the rules it saw broken; empty means the subject keeps it.
type Row = fn(&'static dyn Subject) -> Vec<&'static str>;

fn holds(row: Row) {
    assert_eq!(row(&Real), Vec::<&str>::new());
}

fn red(row: Row, mutant: &'static Mutant) {
    assert_ne!(row(mutant), Vec::<&str>::new(), "{mutant:?}");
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
    red(wrong_seat_refused, &Mutant::AnySeat);
}

#[test]
fn a_call_with_parameters_is_refused() {
    holds(params_refused);
    red(params_refused, &Mutant::ParamsPass);
}

#[test]
fn a_repeated_call_inside_the_spacing_sends_nothing() {
    holds(repeated_call_spaced);
    red(repeated_call_spaced, &Mutant::NoSpacing);
}

#[test]
fn the_plain_call_is_accepted_after_one_sync() {
    holds(plain_answer);
    red(plain_answer, &Mutant::NoResync);
}
