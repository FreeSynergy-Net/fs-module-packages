//! Rows of the offers an install may use: the rpm object takes part only on a machine of the rpm family, so an offer
//! with a file for `+rpm` is never chosen on another system (no object, no targets, no candidate file).
//!
//! Pattern: black-box test over the public `fitting` and a hand-made host.

use std::sync::Arc;

use fs_kernel_interfaces::module::Value;
use fs_kernel_interfaces::object::Host;
use fs_package::{Shelf, ShelfLimits};
use fs_package_service::{OsObject, RpmSystem, fitting};

fn host(triplet: &str, id: &str, like: &str) -> Host {
    Host::new(
        triplet,
        vec![
            Value::new("os-release.id", id),
            Value::new("os-release.id-like", like),
        ],
    )
}

/// The rpm object of a test, as the module builds it.
fn systems(folder: &std::path::Path) -> Vec<Arc<dyn OsObject>> {
    let shelf = Shelf::new(ShelfLimits::default());
    vec![Arc::new(RpmSystem::new(folder, Arc::new(shelf)))]
}

// The rpm object is built for Unix only; on a Windows build it never fits any machine, so this claim is a Linux one.
#[cfg(target_os = "linux")]
#[test]
fn the_rpm_object_fits_machines_of_the_rpm_family() {
    let dir = tempfile::tempdir().unwrap();
    for (id, like) in [
        ("fedora", ""),
        ("rocky", "rhel centos fedora"),
        ("nobara", "fedora"),
    ] {
        let host = host("x86_64-unknown-linux-gnu", id, like);
        assert_eq!(fitting(systems(dir.path()), &host).len(), 1, "{id}");
    }
}

#[test]
fn the_rpm_object_stays_out_on_other_systems_so_no_rpm_offer_has_a_target() {
    let dir = tempfile::tempdir().unwrap();
    let others = [
        host("x86_64-unknown-linux-gnu", "debian", ""),
        host("x86_64-unknown-linux-gnu", "ubuntu", "debian"),
        host("x86_64-unknown-linux-gnu", "arch", ""),
        host("x86_64-pc-windows-msvc", "", ""),
        host("aarch64-apple-darwin", "", ""),
    ];
    for host in &others {
        let fits = fitting(systems(dir.path()), host);
        assert!(fits.is_empty(), "{}", host.triplet);
    }
}
