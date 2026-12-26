//! The arguments of an elevated run are typed: a compiled-in word, a package name, or a file of the private place; never a
//! string (the `compile_fail` rows sit on `Argument`). And a program whose file was never read has no place in an elevated run.
//!
//! Pattern: Test (rows over the value objects `PrivatePath`, `Argument` and `ElevatedRun`), with a made-up tool and a bench folder of the kit.

#![cfg(all(unix, feature = "kit"))]

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use fs_module_packages_system::kit::{Bench, bench_folder};
use fs_module_packages_system::{
    Anchor, Argument, ElevatedRun, OsRefusalKind, PackageName, PrivatePath, ProgramOrigin,
    TrustedProgram,
};

/// The private place of a test: a fresh folder below the test binary (never below /tmp), its path a real path.
fn place() -> (Bench, Anchor) {
    let bench = bench_folder("elevated-arguments-");
    fs::create_dir(&bench.files).expect("the private place");
    let anchor = Anchor::new(bench.files.clone()).expect("absolute");
    (bench, anchor)
}

/// A tool of the system made up for the kit: no file was read, so it has no identity.
fn made_up_tool() -> TrustedProgram {
    TrustedProgram::made_up_for_kit("/usr/bin/good".into(), ProgramOrigin::SystemTool)
}

fn refused(place: &Anchor, path: &Path) -> bool {
    PrivatePath::new(place, path).is_err_and(|e| e.kind() == OsRefusalKind::Forbidden)
}

#[test]
fn a_file_inside_the_place_is_a_private_path() {
    let (_dir, place) = place();
    let file = place.path().join("one.deb");
    fs::write(&file, b"x").unwrap();
    let private = PrivatePath::new(&place, &file).expect("inside");
    assert_eq!(private.path(), file);
}

#[test]
fn a_file_outside_the_place_is_refused() {
    let (_dir, place) = place();
    let (_other_dir, other) = self::place();
    let file = other.path().join("two.deb");
    fs::write(&file, b"x").unwrap();
    assert!(refused(&place, &file));
}

#[test]
fn the_place_itself_a_folder_and_a_missing_file_are_refused() {
    let (_dir, place) = place();
    assert!(refused(&place, place.path()));
    let folder = place.path().join("sub");
    fs::create_dir(&folder).unwrap();
    assert!(refused(&place, &folder));
    assert!(refused(&place, &place.path().join("missing.deb")));
}

#[test]
fn a_climbing_or_dotted_path_is_refused_even_when_it_lands_inside() {
    let (_dir, place) = place();
    let file = place.path().join("one.deb");
    fs::write(&file, b"x").unwrap();
    assert!(refused(&place, &place.path().join("sub/../one.deb")));
    assert!(refused(&place, &place.path().join("./one.deb")));
    assert!(refused(&place, Path::new("one.deb")));
}

#[test]
fn a_link_as_the_file_or_on_the_way_is_refused() {
    let (_dir, place) = place();
    let (_other_dir, other) = self::place();
    let target = other.path().join("secret");
    fs::write(&target, b"x").unwrap();
    let link = place.path().join("link.deb");
    symlink(&target, &link).unwrap();
    assert!(refused(&place, &link));
    let folder_link = place.path().join("folder");
    symlink(other.path(), &folder_link).unwrap();
    assert!(refused(&place, &folder_link.join("secret")));
}

#[test]
fn arguments_are_rendered_as_the_program_receives_them() {
    let (_dir, place) = place();
    let file = place.path().join("one.deb");
    fs::write(&file, b"x").unwrap();
    let tool = made_up_tool();
    let run = ElevatedRun::made_up_for_kit(
        tool,
        vec![
            Argument::Flag("install"),
            Argument::EndOfOptions,
            Argument::Package(PackageName::new("fs-demo").unwrap()),
            Argument::File(PrivatePath::new(&place, &file).unwrap()),
        ],
    )
    .unwrap();
    let rendered: Vec<_> = run
        .arguments()
        .iter()
        .map(|a| a.to_string_lossy())
        .collect();
    assert_eq!(rendered[0], "install");
    assert_eq!(rendered[1], "--");
    assert_eq!(rendered[2], "fs-demo");
    assert_eq!(rendered[3], file.to_string_lossy());
    assert_eq!(run.typed_arguments().len(), 4);
}

#[test]
fn a_package_name_cannot_open_an_option() {
    assert!(PackageName::new("--root=/x").is_none());
    assert!(PackageName::new("-y").is_none());
    assert!(PackageName::new("a b").is_none());
}

#[test]
fn a_program_without_the_identity_of_a_checked_file_is_never_elevated() {
    // a tool made up for the kit has NO identity (no real file was read): the real constructor refuses it
    let tool = made_up_tool();
    assert!(tool.identity().is_none());
    let refused = ElevatedRun::new(tool, Vec::new()).unwrap_err();
    assert_eq!(refused.kind(), OsRefusalKind::Forbidden);
}
