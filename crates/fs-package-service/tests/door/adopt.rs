//! Pattern: black-box test - the update of a package this module has no record of: only when the system proves the
//! signer of our channel, the record only after the verified install, everything else refused and untouched.

use crate::world::{NAME, World};
use crate::{command, done, failed, job, person, rows, value};

/// The channel key of the pretended machine is `7e57` x 10; the key id of a version 4 signature is its last 16 digits.
const OURS: &str = "known key:7e577e577e577e57 repo:freesynergy";

/// A machine that has the program outside the installer, with `origin`, and a newer offer.
fn outside(origin: &'static str) -> World {
    let world = World::new("2.0.0");
    world.get().installed.insert(NAME.into(), "1.0.0".into());
    world.get().origin = origin;
    world
}

fn only_row(
    all: Vec<fs_kernel_interfaces::module::RecordView>,
) -> fs_kernel_interfaces::module::RecordView {
    assert_eq!(all.len(), 1);
    all.into_iter().next().unwrap()
}

#[test]
fn a_proven_signer_is_updated_and_adopted_only_after_the_verified_install() {
    let world = outside(OURS);
    person(&world, async |link| {
        let link = link.as_ref();
        let theirs = only_row(rows(link, "package").await);
        assert_eq!(value(&theirs, "state"), "not-ours");
        assert!(theirs.may.iter().any(|m| m == "package.update"));
        assert!(
            !value(&theirs, "note").is_empty(),
            "the person is told it will be managed"
        );
        // the one-record page says the same
        let one = crate::replay::one(link, NAME).await;
        assert!(one.may.iter().any(|m| m == "package.update"));
        assert_eq!(job(link, "package.update").await.unwrap(), done());
        let now = only_row(rows(link, "package").await);
        assert_eq!(value(&now, "state"), "installed", "a record exists now");
        assert_eq!(value(&now, "version"), "2.0.0");
        assert_eq!(value(&now, "source"), "reference");
    });
    assert_eq!(world.get().changes, ["install tool 2.0.0"]);
}

#[test]
fn every_other_origin_is_refused_and_nothing_changes() {
    for origin in [
        "",
        "known key:1111111111111111",
        "known repo:freesynergy",
        "known key:1111111111111111 repo:fedora",
        "known key:7e577e577e577e5 repo:freesynergy",
    ] {
        let world = outside(origin);
        person(&world, async |link| {
            let link = link.as_ref();
            let theirs = only_row(rows(link, "package").await);
            assert_eq!(theirs.may, ["package.open"], "{origin}");
            let refused = link
                .send(command("package.update", NAME))
                .await
                .unwrap_err();
            assert_eq!(refused.detail(), "other-source", "{origin}");
            assert_eq!(
                value(&only_row(rows(link, "package").await), "state"),
                "not-ours"
            );
        });
        assert!(world.get().changes.is_empty(), "{origin}");
    }
}

#[test]
fn a_failed_install_leaves_no_record() {
    let world = outside(OURS);
    world.get().bad_signature = true;
    person(&world, async |link| {
        let link = link.as_ref();
        let ended = job(link, "package.update").await.unwrap();
        assert_eq!(ended, failed("signature-missing"));
        assert_eq!(
            value(&only_row(rows(link, "package").await), "state"),
            "not-ours"
        );
    });
    assert!(world.get().changes.is_empty());
}

#[test]
fn an_origin_that_changes_during_the_download_is_not_adopted() {
    let world = outside(OURS);
    world.get().origin_meanwhile = Some("known key:1111111111111111");
    person(&world, async |link| {
        let link = link.as_ref();
        let ended = job(link, "package.update").await.unwrap();
        assert_eq!(ended, failed("other-source"));
        assert_eq!(
            value(&only_row(rows(link, "package").await), "state"),
            "not-ours"
        );
    });
    assert!(world.get().changes.is_empty());
}

#[test]
fn what_an_update_always_refuses_is_refused_for_an_adoption_too() {
    // not newer
    let world = outside(OURS);
    "1.0.0".clone_into(&mut world.get().offered);
    person(&world, async |link| {
        let refused = link
            .send(command("package.update", NAME))
            .await
            .unwrap_err();
        assert_eq!(refused.detail(), "refused no-downgrade not-newer");
    });
    // while it runs
    let world = outside(OURS);
    world.get().running = Some("yes");
    person(&world, async |link| {
        let refused = link
            .send(command("package.update", NAME))
            .await
            .unwrap_err();
        assert!(refused.detail().starts_with("running"));
    });
    assert!(world.get().changes.is_empty());
}

#[test]
fn a_file_verified_by_another_trusted_key_is_not_adopted_even_when_the_package_names_the_channel_too()
 {
    // the installed rpm carries TWO claims (the channel key and a foreign X), and the catalog's file is signed by X
    let world = outside("known key:7e577e577e577e57 key:1111111111111111");
    world.get().signer = "1111111111111111111111111111111111111111";
    person(&world, async |link| {
        let link = link.as_ref();
        let ended = job(link, "package.update").await.unwrap();
        assert_eq!(ended, failed("other-source"));
        assert_eq!(
            value(&only_row(rows(link, "package").await), "state"),
            "not-ours"
        );
    });
    assert!(world.get().changes.is_empty());
}
