//! Floor row moved unchanged from `fs-lib-package-command` (tests/launchable.rs, 24.12.2026): only an absolute, clean path makes a launch.

use std::path::Path;

use fs_module_packages_system::Launch;

/// An absolute path of the platform the test runs on (a `/usr/...` path is not absolute on Windows).
const ABS: &str = if cfg!(windows) {
    r"C:\usr\bin\fs-tasks"
} else {
    "/usr/bin/fs-tasks"
};

#[test]
fn an_absolute_clean_path_makes_a_launch_nothing_else_does() {
    assert!(Launch::of(Path::new(ABS)).is_some());
    for bad in [
        "fs-tasks",
        "bin/fs-tasks",
        "/usr/../bin/fs-tasks",
        r"C:\usr\..\bin\fs-tasks",
        r"C:\usr\.. \bin\fs-tasks",
        r"C:\usr\...\bin\fs-tasks",
        r"C:\usr\a:s\fs-tasks",
        r"C:\usr\NUL\fs-tasks",
        "/usr/./bin/x",
        "/usr/bin/a\nb",
        "",
    ] {
        assert!(Launch::of(Path::new(bad)).is_none(), "{bad:?}");
    }
}
