//! From the confirmation to the shelf and its guard.

use std::sync::atomic::Ordering;

use fs_kernel_catalogs::software::Offer;
use fs_kernel_signing::{Digest, Stage};
use fs_package::{Shelf, ShelfLimits};

use crate::common::{self, gates, machine, offer, release};
use crate::setup::{BYTES, Setup, artifact, empty, offered};

#[test]
fn the_checked_bytes_reach_the_shelf_and_leave_with_the_guard() {
    let setup = Setup::new();
    let (offer, gates, machine) = (offered(artifact()), gates(), machine());
    let shelf = Shelf::new(ShelfLimits::default());
    let admitted = gates.judge(&offer, &machine).unwrap();
    let downloaded = setup
        .downloader()
        .download(admitted, &setup.person)
        .unwrap();
    assert_eq!(setup.person.done.load(Ordering::SeqCst), BYTES.len());
    let checked = downloaded.check(&setup.verifiers, &setup.person).unwrap();
    assert!(empty(setup.folder.path()));
    let digest = Digest::of(BYTES);
    assert!(
        shelf.staged(&digest).is_none(),
        "not before the confirmation"
    );

    let ready = checked.confirm(&offer, &gates, &machine, &shelf).unwrap();
    assert_eq!(ready.digest(), &digest);
    assert_eq!(ready.signer(), "abcdefabcdefabcdefabcdefabcdefabcdefabcd");
    assert_eq!(ready.version().as_str(), "1.0.0");
    let staged = shelf.clone().staged(&digest).unwrap();
    assert_eq!(staged.bytes(), BYTES);
    assert!(!staged.withdrawn());
    drop(ready);
    assert!(staged.withdrawn());
    assert!(shelf.staged(&digest).is_none());
}

#[test]
fn a_cancelled_guard_gives_nothing_out() {
    let setup = Setup::new();
    let (offer, gates, machine) = (offered(artifact()), gates(), machine());
    let shelf = Shelf::default();
    let admitted = gates.judge(&offer, &machine).unwrap();
    let ready = setup
        .downloader()
        .download(admitted, &setup.person)
        .and_then(|d| d.check(&setup.verifiers, &setup.person))
        .and_then(|c| c.confirm(&offer, &gates, &machine, &shelf))
        .unwrap();
    let staged = shelf.staged(&Digest::of(BYTES)).unwrap();
    ready.held().cancel();
    assert!(staged.withdrawn());
    assert!(shelf.staged(&Digest::of(BYTES)).is_none());
}

/// `confirm` against the catalog as `now`, on a shelf with these limits.
fn confirm(now: &Offer, shelf: &Shelf) -> Result<fs_package::Ready, fs_package::Stop> {
    let setup = Setup::new();
    let (then, gates, machine) = (offered(artifact()), gates(), machine());
    let admitted = gates.judge(&then, &machine).unwrap();
    setup
        .downloader()
        .download(admitted, &setup.person)?
        .check(&setup.verifiers, &setup.person)?
        .confirm(now, &gates, &machine, shelf)
}

#[test]
fn the_current_catalog_is_judged_again_before_anything_is_staged() {
    let withdrawn = offer(vec![release("1.0.0", Vec::new())]);
    let mut coming_soon = offered(artifact());
    coming_soon
        .properties
        .insert("fs:kind".to_owned(), "server".to_owned());
    let newer = {
        let mut next = artifact();
        next.cell.version = common::version("1.0.1");
        offer(vec![release("1.0.1", vec![next])])
    };
    let rebuilt = offered({
        let mut other = artifact();
        other.digest = common::digest('b');
        other
    });
    let resigned = offered({
        let mut other = artifact();
        other.signature = other.signature.map(|mut s| {
            s.url = Some("https://example.net/other.asc".to_owned());
            s
        });
        other
    });
    for now in [withdrawn, coming_soon, newer, rebuilt, resigned] {
        let shelf = Shelf::default();
        let stop = confirm(&now, &shelf).unwrap_err();
        assert_eq!(stop.code(), "catalog-changed", "{now:?}");
        assert!(shelf.staged(&Digest::of(BYTES)).is_none());
    }
}

#[test]
fn the_shelf_is_bounded_and_holds_one_guard_per_hash() {
    let now = offered(artifact());
    for limits in [
        ShelfLimits {
            files: 0,
            bytes: 1000,
        },
        ShelfLimits {
            files: 1,
            bytes: BYTES.len() as u64 - 1,
        },
    ] {
        let stop = confirm(&now, &Shelf::new(limits)).unwrap_err();
        assert_eq!(stop.code(), "stage-full");
    }
    let shelf = Shelf::new(ShelfLimits {
        files: 2,
        bytes: 1000,
    });
    let first = confirm(&now, &shelf).unwrap();
    assert_eq!(confirm(&now, &shelf).unwrap_err().code(), "already-staged");
    assert!(
        shelf.staged(first.digest()).is_some(),
        "the first one stays"
    );
}
