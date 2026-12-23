//! Rows of the shelf: a checked file waits there only while its run lasts, and nothing stays when the run ends.
//!
//! Pattern: black-box test over the pretended machine (`world`), whose shelf the test can look at.

use fs_kernel_signing::{Digest, Stage as _};

use crate::set::{DEP, simple};
use crate::world::{NAME, World};
use crate::{job, person};

/// Whether the file of this package and version still waits on the shelf of the machine.
fn waits(world: &World, name: &str, version: &str) -> bool {
    let shelf = world.get().shelf.clone().expect("the machine was built");
    shelf
        .staged(&Digest::of(&World::file(name, version)))
        .is_some()
}

fn install(world: &World) -> (String, String) {
    let mut ended = None;
    person(world, async |link| {
        ended = Some(job(link.as_ref(), "package.install").await.unwrap());
    });
    ended.unwrap()
}

#[test]
fn the_file_waits_while_the_system_reads_it_and_is_gone_once_the_command_answered() {
    let world = World::new("1.0.0");
    assert_eq!(install(&world), ("done".into(), String::new()));
    assert_eq!(world.get().waited_during_run, Some(true));
    assert!(
        !waits(&world, NAME, "1.0.0"),
        "nothing is left on the shelf"
    );
}

#[test]
fn a_set_leaves_nothing_on_the_shelf_when_its_run_ended() {
    let world = simple();
    assert_eq!(install(&world), ("done".into(), String::new()));
    assert!(!waits(&world, NAME, "1.0.0"));
    assert!(!waits(&world, DEP, "2.0.0"));
}

#[test]
fn a_run_that_is_refused_before_the_system_is_asked_leaves_nothing_on_the_shelf() {
    let world = World::new("1.0.0");
    world.get().needs = vec!["fs-module-x"];
    let (state, _) = install(&world);
    assert_eq!(state, "failed");
    assert_eq!(
        world.get().waited_during_run,
        None,
        "the system never read it"
    );
    assert!(
        !waits(&world, NAME, "1.0.0"),
        "an unclaimed file is dropped"
    );
}
