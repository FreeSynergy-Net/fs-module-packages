//! The feature `kit` of this crate is a set of test doubles (a privilege that always agrees, a signer that vouches for any bytes). No
//! crate of the workspace may turn it on through a normal or build dependency, and it is not a default feature.

use std::fs;
use std::path::PathBuf;

fn workspace_manifests() -> Vec<PathBuf> {
    let crates = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the crates folder")
        .to_path_buf();
    let mut found: Vec<PathBuf> = fs::read_dir(&crates)
        .expect("the crates folder")
        .filter_map(|entry| Some(entry.ok()?.path().join("Cargo.toml")))
        .filter(|path| path.is_file())
        .collect();
    found.push(crates.parent().expect("the workspace").join("Cargo.toml"));
    found.sort();
    found
}

/// The lines of a manifest that sit in a table that is not a dev-dependencies table, with their table header.
fn outside_dev(text: &str) -> Vec<(String, String)> {
    let mut table = String::new();
    let mut lines = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            line.clone_into(&mut table);
        } else if !table.contains("dev-dependencies") {
            lines.push((table.clone(), line.to_owned()));
        }
    }
    lines
}

/// Every line, outside the dev tables, that names the crate and the feature `kit` (on one line, or in a `features` list of its own).
fn takes_the_kit(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut about_us = false;
    for (table, line) in outside_dev(text) {
        let dependency_table = table.contains("dependencies");
        if dependency_table && line.starts_with("fs-module-packages-system") {
            about_us = true;
            if line.contains("\"kit\"") {
                found.push(format!("{table}: {line}"));
            }
        } else if about_us && line.contains("\"kit\"") && line.contains("features") {
            found.push(format!("{table}: {line}"));
        } else if !line.is_empty() && !line.starts_with("features") {
            about_us = false;
        }
    }
    found
}

#[test]
fn no_crate_takes_the_kit_through_a_normal_or_build_dependency() {
    let mut offenders = Vec::new();
    for manifest in workspace_manifests() {
        let text = fs::read_to_string(&manifest).expect("a manifest");
        for hit in takes_the_kit(&text) {
            offenders.push(format!("{}: {hit}", manifest.display()));
        }
    }
    assert!(offenders.is_empty(), "{offenders:#?}");
}

#[test]
fn the_kit_is_no_default_feature() {
    let text = fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"))
        .expect("the manifest");
    let default = text
        .lines()
        .find(|line| line.trim_start().starts_with("default"));
    assert!(
        default.is_none_or(|line| !line.contains("kit")),
        "{default:?}"
    );
}

#[test]
fn the_check_sees_a_kit_in_a_normal_dependency_and_lets_a_dev_one_pass() {
    let bad = "[dependencies]\nfs-module-packages-system = { version = \"0.1.0\", path = \"../x\", features = [\"kit\"] }\n";
    let bad_build = "[build-dependencies]\nfs-module-packages-system = { path = \"../x\", features = [\"kit\"] }\n";
    let bad_split = "[target.'cfg(unix)'.dependencies]\nfs-module-packages-system = { path = \"../x\" }\nfeatures = [\"kit\"]\n";
    let good = "[dev-dependencies]\nfs-module-packages-system = { path = \"../x\", features = [\"kit\"] }\n";
    let plain = "[dependencies]\nfs-module-packages-system = { path = \"../x\" }\n";
    assert_eq!(takes_the_kit(bad).len(), 1);
    assert_eq!(takes_the_kit(bad_build).len(), 1);
    assert_eq!(takes_the_kit(bad_split).len(), 1);
    assert_eq!(takes_the_kit(good), Vec::<String>::new());
    assert_eq!(takes_the_kit(plain), Vec::<String>::new());
}
