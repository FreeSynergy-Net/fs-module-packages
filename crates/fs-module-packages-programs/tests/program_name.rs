//! The rule of `ProgramName` (the real one of fs-core-value: the rows stay here as the rule this crate relies on).
//!
//! Pattern: Test (rows of the value object this crate relies on).

use fs_core_value::{CheckedName, ProgramName};

fn refused(text: &str) -> bool {
    ProgramName::parse(text).is_err()
}

#[test]
fn a_name_is_the_short_form() {
    for ok in ["calendars", "a", "x1", "mail-box", "a-b-c", &"a".repeat(32)] {
        assert_eq!(ProgramName::parse(ok).unwrap().as_str(), ok);
    }
}

#[test]
fn what_is_no_name_is_refused() {
    for bad in [
        "",
        " ",
        "Calendars",
        "-a",
        "a-",
        "a--b",
        "a b",
        "a_b",
        "fs-calendars",
        "fs-",
        "language",
        "con",
        "prn",
        "aux",
        "nul",
        "com1",
        "lpt9",
        "ä",
    ] {
        assert!(refused(bad), "{bad:?}");
    }
    assert!(refused(&"a".repeat(33)));
    assert!(!refused("com10"), "only com1 to com9 are device names");
}

#[test]
fn look_alike_names_do_not_match() {
    assert_ne!(
        ProgramName::parse("calendar").unwrap(),
        ProgramName::parse("calendars").unwrap()
    );
    assert!(refused("calendars\n"));
    assert!(refused("calen\u{200b}dars"));
}
