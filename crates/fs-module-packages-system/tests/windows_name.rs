//! Floor rows moved unchanged from `fs-lib-package-command` (24.12.2026). Kit rows of the Windows reading of a path part (the rule of the Windows reading of a path part): a trailing dot or space, `:` and device names are refused.
use fs_module_packages_system::windows_name::parts_are_plain;

fn plain(path: &str) -> bool {
    parts_are_plain(path.split('\\'))
}

#[test]
fn an_ordinary_windows_path_is_plain() {
    assert!(plain(r"C:\Program Files\fs\fs-tasks.exe"));
    assert!(plain(r"d:\usr\bin\x"));
}

#[test]
fn a_part_ending_in_a_dot_or_a_space_is_refused() {
    for bad in [
        r"C:\usr\.. \bin\x",
        r"C:\usr\...\bin\x",
        r"C:\usr\x.\bin",
        r"C:\usr\x \bin",
        r"C:\usr\bin\x.",
    ] {
        assert!(!plain(bad), "{bad:?}");
    }
}

#[test]
fn a_colon_after_the_drive_letter_is_refused() {
    for bad in [r"C:\usr\a:s\x", r"C:\usr\x:$DATA", r"C:x\y", r"CC:\usr"] {
        assert!(!plain(bad), "{bad:?}");
    }
}

#[test]
fn a_device_name_is_refused_with_or_without_an_extension() {
    for bad in [
        r"C:\usr\CON",
        r"C:\usr\nul",
        r"C:\usr\Com1.txt",
        r"C:\usr\LPT9.exe",
        r"C:\usr\aux ",
        r"C:\usr\prn.x",
    ] {
        assert!(!plain(bad), "{bad:?}");
    }
    assert!(plain(r"C:\usr\console\x"));
    assert!(plain(r"C:\usr\com10\x"));
}
