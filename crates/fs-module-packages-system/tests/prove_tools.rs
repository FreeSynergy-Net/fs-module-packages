//! Rows of the proof of a system tool (advisor row M3 of fs-kernel-os 0.10.0, `tests/prove_tools.rs` and `tests/prove.rs`): the
//! closed list, the names, the floors and the walk on the real tools of the system. Ported 25.12.2026; only the construction changed
//! (the two lists are parameters, no `Places`).

#![cfg(any(target_os = "linux", target_os = "android"))] // the tool floor (/usr, /bin, /sbin) and the real tools these rows read exist on these systems only; other targets trust nothing

use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

use fs_module_packages_system::{Anchor, PlaceRefusal, ProgramOrigin, trust_system_tool};

fn bin() -> Anchor {
    Anchor::new("/usr/bin").expect("absolute")
}

fn listed(paths: &[&str]) -> Vec<PathBuf> {
    paths.iter().map(PathBuf::from).collect()
}

/// Whether every level of `path` is a root-owned plain folder or file that nobody else may write (what the walk asks).
fn root_owned_plain(path: &Path) -> bool {
    let mut level = PathBuf::new();
    path.components().all(|part| {
        level.push(part);
        std::fs::symlink_metadata(&level).is_ok_and(|meta| {
            !meta.file_type().is_symlink() && meta.uid() == 0 && meta.mode() & 0o022 == 0
        })
    })
}

#[test]
fn only_a_listed_tool_that_is_no_launcher_is_elevatable() {
    // somebody lists the shell, env and python: the name floor still refuses them; `ls` is harmless but NOT listed
    let elevatable = listed(&[
        "/usr/bin/true",
        "/usr/bin/sh",
        "/usr/bin/env",
        "/usr/bin/python3",
    ]);
    for launcher in ["/usr/bin/sh", "/usr/bin/env", "/usr/bin/python3"] {
        assert_eq!(
            trust_system_tool(&[bin()], &elevatable, Path::new(launcher)),
            Err(PlaceRefusal::Launcher),
            "{launcher} is never elevated, even listed"
        );
    }
    // a root-owned tool with a harmless name that the caller did not list is refused too
    assert_eq!(
        trust_system_tool(&[bin()], &elevatable, Path::new("/usr/bin/ls")),
        Err(PlaceRefusal::NotListed)
    );
    assert_eq!(
        trust_system_tool(&[bin()], &elevatable, Path::new("/usr/bin/harmless-tool")),
        Err(PlaceRefusal::NotListed)
    );
}

#[test]
fn the_name_floor_refuses_a_listed_shell_the_identity_row_is_in_prove_rs() {
    // The IDENTITY row (a file with the device and inode of `sh` is a launcher under any name) is the unit row
    // `a_file_with_the_identity_of_sh_is_a_launcher_under_any_name` in src/prove/identity_tests.rs.
    assert_eq!(
        trust_system_tool(
            &[bin()],
            &listed(&["/usr/bin/sh"]),
            Path::new("/usr/bin/sh")
        ),
        Err(PlaceRefusal::Launcher)
    );
}

#[test]
fn versioned_interpreters_and_debuggers_are_launchers_by_prefix_or_name() {
    let names = [
        "perl5.36",
        "ruby3.2",
        "lua5.4",
        "nodejs",
        "php8.2",
        "python3.12",
        "tclsh",
        "wish",
        "expect",
        "pwsh",
        "systemd-run",
        "run0",
        "strace",
        "gdb",
    ];
    let elevatable: Vec<PathBuf> = names
        .iter()
        .map(|n| format!("/usr/bin/{n}").into())
        .collect();
    for name in names {
        assert_eq!(
            trust_system_tool(
                &[bin()],
                &elevatable,
                Path::new(&format!("/usr/bin/{name}"))
            ),
            Err(PlaceRefusal::Launcher),
            "{name} is a launcher even when listed"
        );
    }
}

#[test]
fn a_launcher_name_is_refused_even_when_listed_and_below_every_anchor() {
    for launcher in [
        "/usr/bin/bash",
        "/usr/bin/sudo",
        "/usr/sbin/runuser",
        "/usr/bin/xargs",
    ] {
        let anchors = [bin(), Anchor::new("/usr/sbin").expect("absolute")];
        assert_eq!(
            trust_system_tool(&anchors, &listed(&[launcher]), Path::new(launcher)),
            Err(PlaceRefusal::Launcher),
            "{launcher}"
        );
    }
}

#[test]
fn a_path_not_on_the_elevatable_list_is_refused() {
    // an empty list, and a list that names only a neighbour
    assert_eq!(
        trust_system_tool(&[bin()], &[], Path::new("/usr/bin/true")),
        Err(PlaceRefusal::NotListed)
    );
    assert_eq!(
        trust_system_tool(
            &[bin()],
            &listed(&["/usr/bin/false"]),
            Path::new("/usr/bin/true")
        ),
        Err(PlaceRefusal::NotListed)
    );
    // the list holds exact paths, never a folder
    assert_eq!(
        trust_system_tool(&[bin()], &listed(&["/usr/bin"]), Path::new("/usr/bin/true")),
        Err(PlaceRefusal::NotListed)
    );
}

#[test]
fn a_symlink_on_the_way_of_a_real_tool_is_refused() {
    // `/bin` is a link to `usr/bin` on a usr-merged system: a listed tool behind it is refused by the walk. Elsewhere `/bin` is a
    // folder and the row reads nothing it can assert.
    let is_link = std::fs::symlink_metadata("/bin").is_ok_and(|meta| meta.file_type().is_symlink());
    if !is_link {
        eprintln!("SKIP: /bin is no link on this system");
        return;
    }
    assert_eq!(
        trust_system_tool(
            &[Anchor::new("/bin").expect("absolute")],
            &listed(&["/bin/true"]),
            Path::new("/bin/true")
        ),
        Err(PlaceRefusal::LinkOnTheWay)
    );
}

#[test]
fn a_path_below_the_temporary_or_device_places_is_refused_whatever_the_caller_names() {
    for evil in [
        "/tmp/evil",
        "/var/tmp/evil",
        "/dev/shm/evil",
        "/run/user/1000/evil",
        "/proc/self/exe",
        "/sys/evil",
    ] {
        let place = Path::new(evil).parent().expect("a folder");
        let anchors = [
            Anchor::new(place).expect("absolute"),
            Anchor::new("/").expect("absolute"),
        ];
        assert_eq!(
            trust_system_tool(&anchors, &listed(&[evil]), Path::new(evil)),
            Err(PlaceRefusal::Outside),
            "{evil}"
        );
    }
}

#[test]
fn a_relative_or_climbing_path_is_refused_before_anything_is_read() {
    let root = [Anchor::new("/").expect("absolute"), bin()];
    assert_eq!(
        trust_system_tool(&root, &listed(&["usr/bin/true"]), Path::new("usr/bin/true")),
        Err(PlaceRefusal::NotAbsolute)
    );
    assert_eq!(
        trust_system_tool(&root, &listed(&["true"]), Path::new("true")),
        Err(PlaceRefusal::NotAbsolute)
    );
    for climbing in [
        "/usr/bin/../bin/true",
        "/usr/../tmp/evil",
        "/usr/bin/../../tmp/x",
    ] {
        assert_eq!(
            trust_system_tool(&root, &listed(&[climbing]), Path::new(climbing)),
            Err(PlaceRefusal::Outside),
            "{climbing}"
        );
    }
}

#[test]
fn a_path_outside_the_anchors_of_the_caller_is_outside() {
    // below the floor, listed, but below no tools anchor (also none at all)
    let elevatable = listed(&["/usr/bin/true"]);
    assert_eq!(
        trust_system_tool(
            &[Anchor::new("/usr/sbin").expect("absolute")],
            &elevatable,
            Path::new("/usr/bin/true")
        ),
        Err(PlaceRefusal::Outside)
    );
    assert_eq!(
        trust_system_tool(&[], &elevatable, Path::new("/usr/bin/true")),
        Err(PlaceRefusal::Outside)
    );
}

#[test]
fn a_caller_that_names_the_root_or_the_home_proves_nothing_outside_the_floor() {
    let root = Anchor::new("/").expect("absolute");
    let home = Anchor::new("/home").expect("absolute");
    for evil in ["/home/anna/bin/x", "/opt/x/bin/tool", "/srv/x", "/x"] {
        assert_eq!(
            trust_system_tool(
                &[root.clone(), home.clone()],
                &listed(&[evil]),
                Path::new(evil)
            ),
            Err(PlaceRefusal::Outside),
            "{evil}"
        );
    }
}

/// A REAL tool of the real system: the floor and the walk read the real /usr/bin.
#[test]
fn a_real_root_owned_tool_on_the_list_is_proved_end_to_end() {
    let path = Path::new("/usr/bin/true");
    if !root_owned_plain(path) {
        // the walk must refuse what it cannot prove
        assert!(trust_system_tool(&[bin()], &listed(&["/usr/bin/true"]), path).is_err());
        eprintln!(
            "SKIP: /usr/bin/true is not root-owned and plain on this system; the refusal was asserted"
        );
        return;
    }
    let tool = trust_system_tool(&[bin()], &listed(&["/usr/bin/true", "/usr/bin/sh"]), path)
        .expect("a root-owned tool of /usr/bin");
    assert_eq!(tool.origin(), ProgramOrigin::SystemTool);
    assert_eq!(tool.path(), path);
    let meta = std::fs::metadata(path).expect("true");
    let identity = tool.identity().expect("the walk keeps the identity");
    assert_eq!((identity.device, identity.inode), (meta.dev(), meta.ino()));
}
