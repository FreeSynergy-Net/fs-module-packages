//! Pattern: Contract test (Guard): the declared forms and the registered forms are compared, one source checks the other.
//! The forms `catalog/forms.json` declares are exactly the forms `forms()` registers (a drift made
//! the list answer 404 and left Update greyed in 0.4.1).

use std::collections::BTreeSet;

use super::forms;

/// `name@major.minor` of every form the catalog file declares.
fn declared() -> BTreeSet<String> {
    declared_in(include_str!("../../../catalog/forms.json"))
}

fn declared_in(json: &str) -> BTreeSet<String> {
    let all: Vec<serde_json::Value> = serde_json::from_str(json).expect("forms.json is JSON");
    all.iter()
        .map(|one| {
            let name = one["name"].as_str().expect("a name");
            let version = one["version"].as_str().expect("a version");
            let mut parts = version.split('.');
            let (major, minor) = (parts.next().unwrap(), parts.next().unwrap());
            format!("{name}@{major}.{minor}")
        })
        .collect()
}

/// `name@major.minor` of every form `forms()` registers (the keys of its debug form).
fn registered() -> BTreeSet<String> {
    let shown = format!("{:?}", forms());
    shown
        .trim_matches(|c| c == '{' || c == '}')
        .split(", ")
        .map(|key| key.trim_matches('"').to_owned())
        .filter(|key| !key.is_empty())
        .collect()
}

#[test]
fn forms_json_is_what_forms_registers() {
    assert_eq!(declared(), registered());
}

#[test]
fn a_bumped_version_is_seen() {
    let json = include_str!("../../../catalog/forms.json").replacen("\"1.1.0\"", "\"1.2.0\"", 1);
    assert_ne!(declared_in(&json), registered());
}
