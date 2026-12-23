//! Pattern: Unit test with doubles - what a not-ours row offers for each answer of `package.origin`: Update only for a
//! signer of our channel that is PROVEN, greyed (fail closed) for everything else.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use fs_kernel_catalogs::software::TargetId;
use fs_kernel_interfaces::module::Applied;
use fs_kernel_interfaces::object::{Host, Keyed, OsBackend, Reply, Stamped};

use super::{CHANNEL, Catalog, OFFERED, System, system, who};
use crate::outside::of;
use crate::system::OsObject;

const OURS_ID: &str = "known key:89abcdef01234567 repo:freesynergy";

/// A system that has `fs-beta` and answers `says` to `package.origin` for it.
fn with_origin(says: &'static str) -> System {
    let mut system = Arc::into_inner(system(&[("fs-beta", "1.2.0")])).expect("one owner");
    system.origins.insert("fs-beta", says);
    system
}

/// The `may` of the one row such a system gives.
async fn may_of(system: System) -> Vec<String> {
    let rows = of(
        Arc::new(system),
        &Catalog(Some(OFFERED.to_vec())),
        &who(),
        &[],
    )
    .await;
    assert_eq!(rows.len(), 1);
    rows[0].may.clone()
}

#[tokio::test]
async fn only_a_proven_signer_of_our_channel_offers_update_with_the_sentence_of_the_adoption() {
    let system = Arc::new(with_origin(OURS_ID));
    let rows = of(
        system.clone(),
        &Catalog(Some(OFFERED.to_vec())),
        &who(),
        &[],
    )
    .await;
    assert_eq!(rows[0].may, ["package.open", "package.update"]);
    assert!(
        rows[0]
            .values
            .iter()
            .any(|v| v.path == "note" && !v.text.is_empty()),
        "the person is told the package will be managed by the installer"
    );
    assert!(rows[0].values.iter().all(|v| v.path != "reason"));
    assert_eq!(
        system.origin_asked.load(Ordering::Relaxed),
        1,
        "once per present package"
    );
    // the full fingerprint of a version 6 style claim is accepted only in full
    let full = format!("known fingerprint:{CHANNEL}");
    let full: &'static str = Box::leak(full.into_boxed_str());
    assert_eq!(
        may_of(with_origin(full)).await,
        ["package.open", "package.update"]
    );
}

#[tokio::test]
async fn every_other_origin_stays_greyed_with_other_source() {
    // foreign signer; no signer (a repository alone, even our own); unknown; the same name from the Fedora repository
    // (signed by Fedora); a claim that is nothing; our key id with only part of the digits
    for says in [
        "known key:1111111111111111",
        "known repo:freesynergy",
        "unknown",
        "known key:1111111111111111 repo:fedora",
        "known key:89abcdef0123456",
        "known key:89abcdef01234567 junk",
        "known fingerprint:1111111111111111111111111111111111111111",
    ] {
        let system = Arc::new(with_origin(says));
        let rows = of(system, &Catalog(Some(OFFERED.to_vec())), &who(), &[]).await;
        assert_eq!(rows[0].may, ["package.open"], "{says}");
        assert!(rows[0].values.iter().any(|v| v.path == "reason"), "{says}");
        assert!(rows[0].values.iter().all(|v| v.path != "note"), "{says}");
    }
}

/// A system that serves `package.state` and nothing else.
struct Mute(System);
impl Keyed for Mute {
    fn key(&self) -> &'static str {
        "rpm"
    }
}
impl OsBackend for Mute {
    fn fits(&self, host: &Host) -> bool {
        self.0.fits(host)
    }
    fn serves(&self, key: &str) -> bool {
        key == "package.state"
    }
    fn run<'a>(&'a self, sent: &'a Stamped) -> Reply<'a, Applied> {
        self.0.run(sent)
    }
}
impl OsObject for Mute {
    fn backend(&self) -> &dyn OsBackend {
        self
    }
    fn targets(&self) -> Vec<TargetId> {
        Vec::new()
    }
    fn channel_signer(&self) -> Option<fs_lib_package_command::Fingerprint> {
        self.0.channel_signer()
    }
}

#[tokio::test]
async fn a_system_without_a_channel_key_or_that_cannot_say_origin_proves_nothing() {
    let mut system = with_origin(OURS_ID);
    system.channel = None;
    assert_eq!(may_of(system).await, ["package.open"]);
    // the backend does not serve package.origin: asked nothing, proves nothing
    let mute = Arc::new(Mute(with_origin(OURS_ID)));
    let rows = of(mute.clone(), &Catalog(Some(OFFERED.to_vec())), &who(), &[]).await;
    assert_eq!(rows[0].may, ["package.open"]);
    assert_eq!(mute.0.origin_asked.load(Ordering::Relaxed), 0);
}
