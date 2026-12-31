//! Rows of the bound of live connections: at most `max` slots at once, a dropped slot is given back, and the bound is never passed.
//!
//! Pattern: Conformance rows – each row names the one thing it proves.

use fs_package_core_service::slots::{MAX_CONNECTIONS, Slots};

#[test]
fn a_slot_past_the_bound_is_refused_and_a_dropped_slot_is_given_back() {
    let slots = Slots::new(2);
    let (a, b) = (slots.take().unwrap(), slots.take().unwrap());
    assert!(slots.take().is_none(), "the bound");
    drop(a);
    let c = slots.take().expect("given back");
    assert!(slots.take().is_none());
    drop((b, c));
    assert!(slots.take().is_some());
}

#[test]
fn many_threads_never_hold_more_than_the_bound() {
    let slots = Slots::new(MAX_CONNECTIONS);
    let held: Vec<_> = (0..MAX_CONNECTIONS * 2)
        .map(|_| {
            let slots = slots.clone();
            std::thread::spawn(move || slots.take())
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|handle| handle.join().unwrap())
        .collect();
    assert_eq!(held.iter().flatten().count(), MAX_CONNECTIONS);
}
