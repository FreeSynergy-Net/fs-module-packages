//! The drain of an old journal entry, the spacing of syncs that answer hellos, and the time box that cuts the retries.
//!
//! Pattern: Test (rows over the processes, in the pretended world of the kit).
#![cfg(feature = "kit")]

use std::time::Duration;

use fs_module_packages_programs::kit::{Fate, World, parent};
use fs_module_packages_programs::{
    Actor, Bounds, BoundsData, Change, Clock, DrainFailure, Generation, JobStore, Journal,
    Reconcile, Reconciled, Withdraw, Withdraws, Word,
};

#[test]
fn an_entry_older_than_the_stale_bound_is_shown_and_never_deleted() {
    let world = World::default();
    let clock = world.offer("net.freesynergy.clock", &["clock"]);
    let entry = Withdraw {
        owner: clock.clone(),
        generation: Generation::stored(1),
        journalled: world.clock.now(),
    };
    world.store.write(&[Change::AddWithdraw(entry)]).unwrap();
    world.clock.advance(world.bounds.stale_journal());
    let drained = Journal::new(world.ports()).drain().unwrap();
    assert_eq!(drained.stale.len(), 1);
    assert_eq!(drained.stale[0].owner, clock);
    assert_eq!(world.store.held().journal.len(), 1);
    assert_eq!(world.log.asked(), []);
    let health = Reconcile::new(world.ports()).health();
    assert_eq!(
        health.withdraws,
        Withdraws {
            pending: 1,
            stale: 1
        }
    );
    assert_eq!(health.last_sync, None);
}

#[test]
fn one_sync_answers_hellos_inside_the_spacing() {
    let world = World::default();
    let reconcile = Reconcile::new(world.ports());
    assert!(matches!(reconcile.on_hello(), Ok(Reconciled::Sent { .. })));
    assert_eq!(reconcile.on_hello(), Ok(Reconciled::Spaced));
    world.clock.advance(world.bounds.hello_spacing());
    assert!(matches!(reconcile.on_hello(), Ok(Reconciled::Sent { .. })));
    assert!(matches!(reconcile.on_start(), Ok(Reconciled::Sent { .. })));
}

#[test]
fn an_empty_table_is_one_empty_page() {
    let world = World::default();
    let sent = Reconcile::new(world.ports()).on_start();
    assert!(matches!(sent, Ok(Reconciled::Sent { sent: (1, 1), .. })));
}

#[test]
fn the_time_box_cuts_the_retries() {
    let mut world = World::default();
    let data = BoundsData {
        retries: 10,
        job_time_box: Duration::from_secs(50),
        ..BoundsData::default()
    };
    world.bounds = Bounds::new(data).unwrap();
    let clock = world.offer("net.freesynergy.clock", &["clock"]);
    world.host.plan(Word::Install, &[Fate::Dropped; 20]);
    let _ = fs_module_packages_programs::Installer::new(world.ports())
        .install(&clock, parent(Actor::Person));
    let stages = world
        .log
        .asked()
        .iter()
        .filter(|asked| asked.word == Word::Install)
        .count();
    assert_eq!(
        stages, 10,
        "every call takes the call bound: 50 s hold the first call and 9 retries"
    );
}

#[test]
fn a_drain_on_its_own_does_not_wait_for_a_running_job() {
    let world = World::default();
    let held = world.store.lock().hold();
    assert_eq!(Journal::new(world.ports()).drain(), Err(DrainFailure::Busy));
    drop(held);
    assert_eq!(world.log.asked(), []);
}
