//! The security rows of the kind: typed arguments, the one reviewed flag list, names that are no files, the tool and its list as
//! constants of the kind, every ending of an elevated run that is not a success, and no run as root without the pinned key.
//!
//! Pattern: Specification rows - new in this crate, over the rows of the old kind. A root-owned staging copy re-measured before `dnf`
//! reads it is a card, not a row: see the CHECKLIST. Written with AI help (Claude Sonnet 5.5).
use std::path::{Path, PathBuf};

use fs_module_packages_system::{Argument, OsRefusalKind, PackageName, PackageNameRefusal};

use crate::test_kit::{Bench, name};
use crate::{Rpm, flags};

fn words(arguments: &[Argument]) -> Vec<&'static str> {
    arguments
        .iter()
        .filter_map(|a| match a {
            Argument::Flag(word) => Some(*word),
            _ => None,
        })
        .collect()
}

fn one_file(bench: &Bench) -> PathBuf {
    let file = bench.files.join("x.rpm");
    std::fs::create_dir_all(&bench.files).unwrap();
    std::fs::write(&file, b"x").unwrap();
    file
}

#[test]
fn the_flags_are_one_reviewed_list_and_nothing_else_is_a_flag() {
    assert_eq!(
        flags::REVIEWED,
        [
            "install",
            "-y",
            "--setopt=metadata_expire=never",
            "--setopt=*.gpgkey=",
            "--setopt=*.gpgcheck=1",
            "--setopt=localpkg_gpgcheck=1",
            "--setopt=install_weak_deps=False",
            "remove"
        ]
    );
    let bench = Bench::new();
    let file = one_file(&bench);
    let install = bench
        .object
        .system()
        .install_arguments(&[&file], &[])
        .unwrap();
    let remove = Rpm::remove_arguments(&name());
    for word in words(&install).into_iter().chain(words(&remove)) {
        assert!(flags::REVIEWED.contains(&word), "{word} is not reviewed");
    }
    assert_eq!(words(&install), flags::INSTALL);
    assert_eq!(words(&remove), ["remove", "-y"]);
}

#[test]
fn the_marker_stands_before_the_first_positional_in_every_run() {
    let bench = Bench::new();
    let file = one_file(&bench);
    let install = bench
        .object
        .system()
        .install_arguments(&[&file], &[])
        .unwrap();
    for run in [install, Rpm::remove_arguments(&name())] {
        let marker = run
            .iter()
            .position(|a| *a == Argument::EndOfOptions)
            .unwrap();
        let first = run
            .iter()
            .position(|a| matches!(a, Argument::File(_) | Argument::Package(_)))
            .unwrap();
        assert!(marker < first);
        assert_eq!(
            run.iter().filter(|a| **a == Argument::EndOfOptions).count(),
            1
        );
    }
}

#[test]
fn only_a_regular_file_of_the_private_place_is_handed_to_dnf() {
    let bench = Bench::new();
    let rpm = bench.object.system();
    std::fs::create_dir_all(&bench.files).unwrap();
    let refused = |path: &Path| rpm.install_arguments(&[path], &[]).unwrap_err().kind();
    assert_eq!(
        refused(Path::new("/usr/bin/dnf5")),
        OsRefusalKind::Forbidden
    );
    assert_eq!(refused(Path::new("x.rpm")), OsRefusalKind::Forbidden);
    assert_eq!(
        refused(&bench.files.join("missing.rpm")),
        OsRefusalKind::Forbidden
    );
    assert_eq!(refused(&bench.files), OsRefusalKind::Forbidden);
    let link = bench.files.join("link.rpm");
    std::os::unix::fs::symlink("/usr/bin/dnf5", &link).unwrap();
    assert_eq!(refused(&link), OsRefusalKind::Forbidden);
    let dotted: PathBuf = bench.files.join(".").join("a.rpm");
    std::fs::write(bench.files.join("a.rpm"), b"x").unwrap();
    assert_eq!(refused(&dotted), OsRefusalKind::Forbidden);
}

#[test]
fn a_name_that_looks_like_a_file_is_never_a_name_and_never_reaches_dnf() {
    for text in ["tasks.rpm", "Tasks.RPM", "tasks.deb", "tasks.tar.gz"] {
        assert_eq!(
            PackageName::parse(text),
            Err(PackageNameRefusal::LooksLikeAFile),
            "{text}"
        );
    }
    for text in ["-tasks", ".tasks", "a/b", "../x", "a b"] {
        assert!(PackageName::new(text).is_none(), "{text}");
    }
    // the header of a package can name it so: it is refused as unreadable, before dnf is asked
    let bench = Bench::new();
    bench.set(|s| s.file = Some((0, "tasks.rpm|1.0.0\n".into())));
    assert_eq!(bench.place("x"), Err("unreadable-package".into()));
    assert!(bench.as_root().is_empty() && bench.clean());
}

#[test]
fn what_dnf_received_is_typed_flags_marker_then_the_file_or_the_name() {
    let bench = Bench::new();
    bench.place("tasks|1.0.0").unwrap();
    let kinds = |ran: &fs_module_packages_system::kit::Ran| -> Vec<&'static str> {
        ran.typed
            .iter()
            .map(|a| match a {
                Argument::Flag(_) => "flag",
                Argument::EndOfOptions => "marker",
                Argument::Package(_) => "package",
                Argument::File(_) => "file",
                _ => "other",
            })
            .collect()
    };
    let mut install = vec!["flag"; flags::INSTALL.len()];
    install.extend(["marker", "file"]);
    assert_eq!(kinds(&bench.as_root()[0]), install);
    bench.object.remove(&name(), bench.privilege()).unwrap();
    assert_eq!(
        kinds(&bench.as_root()[1]),
        ["flag", "flag", "marker", "package"]
    );
}

#[test]
fn a_run_that_timed_out_or_failed_is_refused_and_leaves_no_file() {
    let bench = Bench::new();
    bench.set(|s| s.timeout = true);
    assert_eq!(bench.place("tasks|1.0.0"), Err("dnf did not end".into()));
    assert!(bench.clean());
    bench.set(|s| s.timeout = false);
    bench.set(|s| s.root = 1);
    assert_eq!(bench.place("tasks|1.0.0"), Err("dnf failed".into()));
    assert!(bench.clean());
}

#[test]
fn no_run_as_root_starts_without_the_pinned_key_also_for_a_batch() {
    let bench = Bench::new();
    bench.set(|s| s.keys = String::new());
    let (tasks, notes) = (name(), PackageName::new("notes").unwrap());
    let (a, b) = (
        fs_module_packages_system::kit::staged(b"tasks|1.0.0"),
        fs_module_packages_system::kit::staged(b"notes|1.0.0"),
    );
    let one = fs_module_packages_system::Version::new(1, 0, 0);
    let orders = [
        fs_module_packages_system::Order::new(&tasks, one, &a, ""),
        fs_module_packages_system::Order::new(&notes, one, &b, ""),
    ];
    let refused = bench.object.commit(&orders, bench.privilege()).unwrap_err();
    assert_eq!(refused.detail(), "key-missing");
    assert!(bench.as_root().is_empty() && bench.clean());
}

#[test]
fn every_install_run_takes_no_weak_dependencies_and_confirms_with_y_only() {
    let bench = Bench::new();
    bench.place("tasks|1.0.0").unwrap();
    let ran = bench.as_root();
    let words: Vec<&str> = ran[0].args.iter().map(String::as_str).collect();
    assert!(words.contains(&"--setopt=install_weak_deps=False"));
    assert!(words.contains(&"-y"));
}
