//! Rows of the accepted formats of an install: a file whose format the backend does not take, or whose offer names none, is refused
//! before anything is fetched or staged.
//!
//! Pattern: Conformance rows – each row names the one thing it proves.

#![cfg(unix)]

#[path = "support/source.rs"]
mod source;

use std::path::Path;
use std::sync::Arc;

use fs_package::view::{Format, Target as MachineTarget};
use fs_package::{Gates, Kinds, Machine};
use fs_package_core_service::installer::Installer;
use fs_package_core_service::own_files::OwnFilesTarget;
use fs_package_core_service::signatures::{AcceptAll, gate_verifiers};
use source::{Fixed, offer_of, tar_of};

fn format(word: &str) -> Format {
    Format::new(word).unwrap()
}

/// An installer over one offer whose file names `named` as its format (none when `None`), taking only `accepted`.
fn installer(named: Option<&str>, accepted: &[&str], tree: &Path) -> Installer {
    let bytes = tar_of(&[("bin/prog", "one")]);
    let mut offer = offer_of("clock", None, &bytes, None);
    offer.releases[0].files[0].format = named.map(format);
    let gates = Gates::standard(Kinds::new(["program"], ["server"]), gate_verifiers()).unwrap();
    let machine = Machine::new(vec![
        MachineTarget::parse("linux-gnu+x86_64+tar-gz").unwrap(),
    ]);
    Installer::new(
        gates,
        machine,
        Box::new(Fixed { offer, bytes }),
        Arc::new(AcceptAll),
        Box::new(OwnFilesTarget::below(tree).unwrap()),
    )
    .accepting(accepted.iter().map(|w| format(w)).collect())
}

fn tree() -> tempfile::TempDir {
    tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap()
}

#[test]
fn an_rpm_offer_on_a_deb_only_backend_is_refused_with_its_format_word() {
    let tree = tree();
    let refused = installer(Some("rpm"), &["deb"], tree.path())
        .install("clock")
        .unwrap_err();
    assert_eq!(refused.code, "format-refused");
    assert_eq!(refused.detail.as_deref(), Some("rpm"));
    assert!(!tree.path().join("current/clock").exists());
}

#[test]
fn an_offer_that_names_no_format_is_refused_once_the_backend_lists_its_formats() {
    let tree = tree();
    let refused = installer(None, &["rpm"], tree.path())
        .install("clock")
        .unwrap_err();
    assert_eq!(refused.code, "format-unknown");
    assert!(refused.detail.is_none());
}

#[test]
fn a_format_the_backend_takes_goes_on_to_the_install() {
    let tree = tree();
    let installed = installer(Some("own-files"), &["own-files", "deb"], tree.path())
        .install("clock")
        .unwrap();
    assert_eq!(installed.package, "clock");
    assert!(tree.path().join("current/clock").exists());
}
