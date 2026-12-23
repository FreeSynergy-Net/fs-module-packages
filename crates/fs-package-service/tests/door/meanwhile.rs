//! Pattern: black-box test - what the system turns into while a file is on its way.

use super::world::{NAME, World};
use super::{command, done, failed, job, person, rows};

#[test]
fn an_unknown_system_state_is_never_installed_over() {
    let world = World::new("1.0.0");
    world.get().unknown = true;
    person(&world, async |link| {
        let refused = link
            .send(command("package.install", NAME))
            .await
            .unwrap_err();
        assert_eq!(refused.detail(), "system-state-unknown");
        assert!(rows(link.as_ref(), "job").await.is_empty());
    });
    assert!(world.get().changes.is_empty());
    // The same, when it becomes unknown during the download.
    let world = World::new("1.0.0");
    world.get().unknown_meanwhile = true;
    person(&world, async |link| {
        let ended = job(link.as_ref(), "package.install").await.unwrap();
        assert_eq!(ended, failed("system-state-unknown"));
    });
    assert!(world.get().changes.is_empty());
}

#[test]
fn what_appeared_during_the_download_is_not_installed_over() {
    for (version, why) in [
        ("0.1.0", "already-installed"),
        ("9.9p1", "system-state-unknown"),
    ] {
        let world = World::new("1.0.0");
        world.get().installed_meanwhile = Some(version);
        person(&world, async |link| {
            let link = link.as_ref();
            let ended = job(link, "package.install").await.unwrap();
            assert_eq!(ended, failed(why));
            // never claimed: the system has it, the list says so as not ours
            let listed = rows(link, "package").await;
            assert!(
                listed
                    .iter()
                    .all(|r| crate::value(r, "state") == "not-ours")
            );
        });
        assert!(world.get().changes.is_empty());
    }
}

#[test]
fn an_update_reads_the_installed_version_again_before_the_switch() {
    // Raised above, to the same, and to a text that cannot be ordered; then unknown.
    for (meanwhile, unknown, why) in [
        (Some("3.0.0"), false, "not-newer"),
        (Some("2.0.0"), false, "not-newer"),
        (Some("2.4"), false, "installed-version-unknown"),
        (None, true, "installed-version-unknown"),
    ] {
        let world = World::new("1.0.0");
        person(&world, async |link| {
            let link = link.as_ref();
            assert_eq!(job(link, "package.install").await.unwrap(), done());
            "2.0.0".clone_into(&mut world.get().offered);
            world.get().installed_meanwhile = meanwhile;
            world.get().unknown_meanwhile = unknown;
            assert_eq!(job(link, "package.update").await.unwrap(), failed(why));
        });
        assert_eq!(world.get().changes, ["install tool 1.0.0"], "{why}");
    }
}
