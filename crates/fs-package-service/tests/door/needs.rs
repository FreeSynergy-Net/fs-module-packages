//! Rows of the requires question: what is OURS and missing is refused before the system as administrator is asked.
//!
//! Pattern: black-box test over the pretended machine (`world`), whose requires question counts how often it is asked.

use crate::world::{NAME, World};
use crate::{job, person};

fn install(world: &World) -> (String, String) {
    let mut ended = None;
    person(world, async |link| {
        ended = Some(job(link.as_ref(), "package.install").await.unwrap());
    });
    ended.unwrap()
}

#[test]
fn a_missing_module_of_ours_is_refused_before_the_system_is_asked() {
    let world = World::new("1.0.0");
    world.get().needs = vec![
        "fs-module-x",
        "libc.so.6()(64bit)",
        "freesynergy-core >= 1.0",
    ];
    let (state, why) = install(&world);
    assert_eq!(state, "failed");
    assert!(why.ends_with("needs freesynergy-core fs-module-x"), "{why}");
    assert!(
        world.get().changes.is_empty(),
        "no command reached the system"
    );
}

#[test]
fn everything_present_goes_on() {
    let world = World::new("1.0.0");
    world.get().needs = vec!["fs-module-x", "/bin/sh"];
    world
        .get()
        .installed
        .insert("fs-module-x".into(), "1.0.0".into());
    assert_eq!(install(&world), ("done".into(), String::new()));
    assert_eq!(world.get().asked, 1);
    assert_eq!(world.get().changes, [format!("install {NAME} 1.0.0")]);
}

#[test]
fn a_file_that_fails_the_signature_is_never_asked() {
    let world = World::new("1.0.0");
    world.get().needs = vec!["fs-module-x"];
    world.get().bad_signature = true;
    let (state, _) = install(&world);
    assert_eq!(state, "failed");
    assert_eq!(world.get().asked, 0, "rpm -qp never saw the file");
    assert!(world.get().changes.is_empty());
}

#[test]
fn requirements_that_are_not_ours_are_ignored() {
    let world = World::new("1.0.0");
    world.get().needs = vec![
        "glibc >= 2.34",
        "/usr/bin/env",
        "(foo if bar)",
        "rpmlib(PayloadIsZstd) <= 5.4.18-1",
    ];
    assert_eq!(install(&world), ("done".into(), String::new()));
    assert_eq!(world.get().asked, 1);
}
