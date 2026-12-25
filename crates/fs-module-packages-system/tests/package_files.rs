//! The files of a package: a plain list with an install scope, refused when it is not plain or too long.
//!
//! The paths are built from a root that is absolute on the system the test runs on (a POSIX path is not absolute on Windows).

use std::path::PathBuf;

use fs_module_packages_system::{InstallScope, MAX_FILES, OsRefusalKind, PackageFiles};

#[cfg(windows)]
const ROOT: &str = r"C:\Program Files\fs-demo";
#[cfg(not(windows))]
const ROOT: &str = "/usr/bin";

fn tool() -> PathBuf {
    PathBuf::from(ROOT).join("tool")
}

fn one(path: impl Into<PathBuf>) -> Vec<PathBuf> {
    vec![path.into()]
}

#[test]
fn a_plain_list_keeps_its_paths_and_its_scope() {
    let files = PackageFiles::new(one(tool()), InstallScope::ThisUser).expect("plain");
    assert_eq!(files.paths(), one(tool()).as_slice());
    assert_eq!(files.scope(), InstallScope::ThisUser);
}

#[test]
fn the_default_is_empty_and_system_scope() {
    let files = PackageFiles::default();
    assert_eq!(files.paths().len(), 0);
    assert_eq!(files.scope(), InstallScope::System);
}

#[test]
fn a_path_that_is_not_plain_is_refused() {
    let bad_paths = [
        "relative/tool".to_string(),
        format!("{ROOT}/../etc/passwd"),
        format!("{ROOT}/./tool"),
    ];
    for bad in bad_paths {
        let refused = PackageFiles::new(one(&bad), InstallScope::System).expect_err(&bad);
        assert_eq!(refused.kind(), OsRefusalKind::CannotProve, "{bad}");
    }
}

#[test]
fn a_list_over_the_bound_is_refused_not_cut() {
    let many = vec![tool(); MAX_FILES + 1];
    let refused = PackageFiles::new(many, InstallScope::System).expect_err("over the bound");
    assert_eq!(refused.kind(), OsRefusalKind::CannotProve);
    let edge = vec![tool(); MAX_FILES];
    assert!(PackageFiles::new(edge, InstallScope::System).is_ok());
}

#[test]
fn a_backslash_climb_is_refused_too() {
    let bad_paths = [format!(r"{ROOT}\a\..\b"), format!(r"{ROOT}\a\.\b")];
    for bad in bad_paths {
        let refused = PackageFiles::new(one(&bad), InstallScope::System).expect_err(&bad);
        assert_eq!(refused.kind(), OsRefusalKind::CannotProve, "{bad}");
    }
}
