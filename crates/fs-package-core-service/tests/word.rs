//! Rows of the word `package.install` through one real connection: the real door minter and client, the real handler, the real gates
//! and the real own-files target; the offer is a fixed one and the signature the accept-all double.
//!
//! Pattern: Conformance rows – each row names the one thing it proves.

#![cfg(unix)]

mod support;

use fs_core_contract::{LEVEL, Word, encode_call};
use fs_package_core_service::jobs::State;
use fs_package_core_service::record_host::dev_records;
use support::{Epoch, Fixed, code, exchange, installer, offer_of, output, tar_of, word};

fn fixed(kind: Option<&str>) -> Fixed {
    let bytes = tar_of(&[("bin/prog", "one")]);
    Fixed {
        offer: offer_of("clock", kind, &bytes, None),
        bytes,
    }
}

fn run(
    source: Fixed,
    epoch: Epoch,
    stamped: bool,
    bodies: &[Vec<u8>],
) -> (support::Seen, tempfile::TempDir) {
    let tree = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let records = Box::new(dev_records().unwrap());
    let seen = exchange(
        installer(source, tree.path()),
        records,
        epoch,
        stamped,
        bodies,
    );
    (seen, tree)
}

#[test]
fn an_install_places_the_package_below_the_tree() {
    let (seen, tree) = run(
        fixed(None),
        Epoch::Heard,
        true,
        &[word(&[("offer", "clock")])],
    );
    assert_eq!(
        output(seen.answers[0].as_ref()).as_deref(),
        Some("installed clock 1.0.0")
    );
    let placed = std::fs::read_to_string(tree.path().join("current/clock/bin/prog")).unwrap();
    assert_eq!(placed, "one");
    let jobs = seen.handler.jobs().all();
    assert_eq!((jobs.len(), jobs[0].state.clone()), (1, State::Done));
}

#[test]
fn the_hello_of_the_module_contract_is_answered_on_the_same_socket() {
    let hello = encode_call(Word::Hello, &[0, 0, 0, 0, 0, 0, 0, 0]);
    let (seen, _tree) = run(fixed(None), Epoch::Heard, true, &[hello]);
    let reply = seen.raw[0].as_deref().expect("an answer");
    let fs_core_contract::Answer::Ok(message) = fs_core_contract::split_answer(reply).unwrap()
    else {
        panic!("a problem, not an answer");
    };
    let reader =
        capnp::serialize::read_message(&mut &message[..], capnp::message::ReaderOptions::new())
            .unwrap();
    let root = reader
        .get_root::<fs_core_contract::module_capnp::module::hello_results::Reader<'_>>()
        .unwrap();
    assert_eq!(root.get_level(), LEVEL);
    assert_eq!(
        root.get_provider().unwrap().to_str().unwrap(),
        "fs-package-core-service"
    );
}

#[test]
fn an_offer_nobody_knows_is_refused_and_nothing_is_placed() {
    let (seen, tree) = run(
        fixed(None),
        Epoch::Heard,
        true,
        &[word(&[("offer", "other")])],
    );
    assert_eq!(code(seen.answers[0].as_ref()), "not-offered");
    assert!(!tree.path().join("current").exists());
    assert_eq!(
        seen.handler.jobs().all()[0].state,
        State::Refused("not-offered")
    );
}

#[test]
fn a_kind_the_gates_do_not_install_is_refused_by_the_gates() {
    let (seen, tree) = run(
        fixed(Some("theme")),
        Epoch::Heard,
        true,
        &[word(&[("offer", "clock")])],
    );
    assert_eq!(code(seen.answers[0].as_ref()), "gates-refused");
    assert!(!tree.path().join("current").exists());
}

#[test]
fn bytes_that_are_not_the_hash_of_the_offer_are_never_placed() {
    let mut source = fixed(None);
    source.offer = offer_of(
        "clock",
        None,
        &source.bytes,
        Some(fs_kernel_signing_gates::Digest::of(b"else")),
    );
    let (seen, tree) = run(source, Epoch::Heard, true, &[word(&[("offer", "clock")])]);
    assert_eq!(code(seen.answers[0].as_ref()), "wrong-bytes");
    assert!(!tree.path().join("current").exists());
}

#[test]
fn another_word_or_another_parameter_is_a_bad_call() {
    let bodies = [
        word(&[]),
        word(&[("offer", "clock"), ("zone", "x")]),
        word(&[("zone", "clock")]),
    ];
    let (seen, tree) = run(fixed(None), Epoch::Heard, true, &bodies);
    for answer in &seen.answers {
        assert_eq!(code(answer.as_ref()), "bad-call");
    }
    assert!(!tree.path().join("current").exists());
    assert_eq!(seen.handler.jobs().all().len(), 0);
}

#[test]
fn a_call_while_writes_are_stopped_is_the_one_refusal() {
    let (seen, tree) = run(
        fixed(None),
        Epoch::NotHeard,
        true,
        &[word(&[("offer", "clock")])],
    );
    assert!(seen.raw[0].is_none());
    assert!(!tree.path().join("current").exists());
}

#[test]
fn a_call_without_a_stamp_is_the_one_refusal() {
    let (seen, tree) = run(
        fixed(None),
        Epoch::Heard,
        false,
        &[word(&[("offer", "clock")])],
    );
    assert!(seen.raw[0].is_none());
    assert!(!tree.path().join("current").exists());
}

#[test]
fn a_second_install_of_the_same_offer_after_the_first_is_its_own_done_job() {
    let bodies = [word(&[("offer", "clock")]), word(&[("offer", "clock")])];
    let (seen, _tree) = run(fixed(None), Epoch::Heard, true, &bodies);
    assert_eq!(
        output(seen.answers[1].as_ref()).as_deref(),
        Some("installed clock 1.0.0")
    );
    let states: Vec<State> = seen
        .handler
        .jobs()
        .all()
        .into_iter()
        .map(|job| job.state)
        .collect();
    assert_eq!(states, [State::Done, State::Done]);
}
