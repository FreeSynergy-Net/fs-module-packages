//! Pattern: Scenario test - a set install lives on the job's connection: the caller may leave, another one may stop it.

use std::rc::Rc;
use std::time::Duration;

use fs_kernel_interfaces::object::Dispatch;
use fs_rpc::OsUserIsPerson;

use crate::harness::connections;
use crate::set::simple;
use crate::world::NAME;
use crate::{command, ended, seen};

#[test]
fn a_caller_that_leaves_before_the_commit_still_gets_the_whole_set() {
    let world = simple();
    world.get().hold_commit = true;
    connections(
        &world,
        Rc::new(world.clone()),
        OsUserIsPerson,
        async |connect| {
            let asking: Box<dyn Dispatch> = connect();
            let install = seen(asking.as_ref(), command("package.install", NAME)).await;
            let started = asking.send(install).await.unwrap();
            while !world.get().committing {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            drop(asking);
            world.get().hold_commit = false;
            let (state, why) = ended(connect().as_ref(), &started.record).await;
            // A window ends its connection after every command: the job holds its own, like a single file's job.
            assert_eq!(state, "done", "{why}");
        },
    );
    assert_eq!(
        world.get().commits,
        ["done"],
        "one commit for the whole set"
    );
    assert_eq!(world.get().changes.len(), 2);
}

#[test]
fn a_stop_from_another_connection_takes_the_unfinished_transaction_away() {
    let world = simple();
    world.get().hold_note = true;
    connections(
        &world,
        Rc::new(world.clone()),
        OsUserIsPerson,
        async |connect| {
            let asking: Box<dyn Dispatch> = connect();
            let install = seen(asking.as_ref(), command("package.install", NAME)).await;
            let started = asking.send(install).await.unwrap();
            drop(asking);
            while !world.get().noted {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            let other = connect();
            other
                .send(command("job.cancel", &started.record))
                .await
                .unwrap();
            world.get().hold_note = false;
            let (state, why) = ended(other.as_ref(), &started.record).await;
            assert_ne!(state, "done", "{why}");
        },
    );
    assert!(world.get().changes.is_empty());
    // The withdraw reached the transaction over the job's own, still living connection.
    let commits = world.get().commits.clone();
    assert_eq!(commits.len(), 1, "{commits:?}");
    assert!(
        !["done", "no-connection", "no-transaction"].contains(&commits[0].as_str()),
        "{commits:?}"
    );
}
