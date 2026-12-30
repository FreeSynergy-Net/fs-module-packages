//! A feature named `kit` is a set of test doubles (a privilege that always agrees, a signer that vouches for any bytes, a pretended
//! workflow host). For EVERY crate of the workspace that has one: it is not a default feature, and no crate of the workspace turns
//! it on through a normal or build dependency (a `features` list of the dependency, or a feature other than `kit` that names
//! `<crate>/kit`).
//!
//! Pattern: Test (a guard over the manifests of the workspace, with rows that show the guard sees a broken manifest).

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

/// Every line of a manifest with its table header.
fn lines_in_tables(text: &str) -> Vec<(String, String)> {
    let mut table = String::new();
    let mut lines = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            line.clone_into(&mut table);
        } else if !line.is_empty() && !line.starts_with('#') {
            lines.push((table.clone(), line.to_owned()));
        }
    }
    lines
}

/// The name of the package of a manifest.
fn package_name(text: &str) -> Option<String> {
    lines_in_tables(text)
        .into_iter()
        .find(|(table, line)| table == "[package]" && line.starts_with("name"))
        .and_then(|(_, line)| Some(line.split('"').nth(1)?.to_owned()))
}

/// The value of `feature` in the `[features]` table (an array over several lines is joined), if the manifest has it.
fn feature_value(text: &str, feature: &str) -> Option<String> {
    let mut value: Option<String> = None;
    for (table, line) in lines_in_tables(text) {
        if table != "[features]" {
            continue;
        }
        match &mut value {
            Some(open) if !open.contains(']') => open.push_str(&line),
            Some(_) => break,
            None => {
                let Some((name, rest)) = line.split_once('=') else {
                    continue;
                };
                if name.trim() == feature {
                    value = Some(rest.trim().to_owned());
                }
            }
        }
    }
    value
}

/// Every place, outside the dev tables, where `text` turns on the feature `kit` of the crate `name`.
fn takes_the_kit(text: &str, name: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut about_it = false;
    let forward = [format!("\"{name}/kit\""), format!("\"{name}?/kit\"")];
    for (table, line) in lines_in_tables(text) {
        if table.contains("dev-dependencies") {
            about_it = false;
            continue;
        }
        let dependency_table = table.contains("dependencies");
        let named = line
            .split(['=', ' ', '.'])
            .next()
            .is_some_and(|key| key == name);
        if dependency_table && named {
            about_it = true;
            if line.contains("\"kit\"") {
                found.push(format!("{table}: {line}"));
            }
            continue;
        }
        let table_names_it = dependency_table && table.ends_with(&format!(".{name}]"));
        let listed = (about_it || table_names_it)
            && line.starts_with("features")
            && line.contains("\"kit\"");
        let forwarded = table == "[features]"
            && !line.starts_with("kit")
            && forward.iter().any(|it| line.contains(it.as_str()));
        if listed || forwarded {
            found.push(format!("{table}: {line}"));
        }
        if !line.starts_with("features") {
            about_it = false;
        }
    }
    found
}

/// The crates of the workspace that have a feature named `kit`, with their manifest text.
fn crates_with_a_kit() -> Vec<(String, String)> {
    workspace_manifests()
        .into_iter()
        .filter_map(|manifest| {
            let text = fs::read_to_string(&manifest).expect("a manifest");
            let name = package_name(&text)?;
            feature_value(&text, "kit").map(|_| (name, text))
        })
        .collect()
}

#[test]
fn the_guard_sees_every_crate_with_a_kit() {
    let names: Vec<String> = crates_with_a_kit()
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert!(
        names
            .iter()
            .any(|name| name == "fs-module-packages-programs"),
        "{names:?}"
    );
}

#[test]
fn no_crate_takes_a_kit_through_a_normal_or_build_dependency() {
    let mut offenders = Vec::new();
    for (name, _) in crates_with_a_kit() {
        for manifest in workspace_manifests() {
            let text = fs::read_to_string(&manifest).expect("a manifest");
            for hit in takes_the_kit(&text, &name) {
                offenders.push(format!("{}: {hit}", manifest.display()));
            }
        }
    }
    assert!(offenders.is_empty(), "{offenders:#?}");
}

#[test]
fn no_kit_is_a_default_feature() {
    for (name, text) in crates_with_a_kit() {
        let default = feature_value(&text, "default");
        assert!(
            default
                .as_deref()
                .is_none_or(|value| !value.contains("\"kit\"")),
            "{name}: {default:?}"
        );
    }
}

#[test]
fn the_check_sees_a_kit_in_a_normal_dependency_and_lets_a_dev_one_pass() {
    let us = "fs-module-packages-programs";
    let bad = "[dependencies]\nfs-module-packages-programs = { version = \"0.1.0\", path = \"../x\", features = [\"kit\"] }\n";
    let bad_build = "[build-dependencies]\nfs-module-packages-programs = { path = \"../x\", features = [\"kit\"] }\n";
    let bad_split = "[target.'cfg(unix)'.dependencies]\nfs-module-packages-programs = { path = \"../x\" }\nfeatures = [\"kit\"]\n";
    let bad_table =
        "[dependencies.fs-module-packages-programs]\npath = \"../x\"\nfeatures = [\"kit\"]\n";
    let bad_forward = "[features]\nextra = [\"fs-module-packages-programs/kit\"]\n";
    let good_forward = "[features]\nkit = [\"fs-module-packages-programs/kit\"]\n";
    let good = "[dev-dependencies]\nfs-module-packages-programs = { path = \"../x\", features = [\"kit\"] }\n";
    let plain = "[dependencies]\nfs-module-packages-programs = { path = \"../x\" }\n";
    let other = "[dependencies]\nfs-module-packages-programs-more = { path = \"../x\", features = [\"kit\"] }\n";
    assert_eq!(takes_the_kit(bad, us).len(), 1);
    assert_eq!(takes_the_kit(bad_build, us).len(), 1);
    assert_eq!(takes_the_kit(bad_split, us).len(), 1);
    assert_eq!(takes_the_kit(bad_table, us).len(), 1);
    assert_eq!(takes_the_kit(bad_forward, us).len(), 1);
    assert_eq!(takes_the_kit(good_forward, us), Vec::<String>::new());
    assert_eq!(takes_the_kit(good, us), Vec::<String>::new());
    assert_eq!(takes_the_kit(plain, us), Vec::<String>::new());
    assert_eq!(takes_the_kit(other, us), Vec::<String>::new());
}

#[test]
fn the_check_sees_the_kit_of_the_programs_crate_and_a_kit_in_default() {
    let programs = "fs-module-packages-programs";
    let bad =
        "[dependencies]\nfs-module-packages-programs = { path = \"../x\", features = [\"kit\"] }\n";
    assert_eq!(takes_the_kit(bad, programs).len(), 1);
    let in_default =
        "[package]\nname = \"x\"\n\n[features]\ndefault = [\n  \"std\",\n  \"kit\",\n]\nkit = []\n";
    let default = feature_value(in_default, "default");
    assert!(default.is_some_and(|value| value.contains("\"kit\"")));
    let without = "[features]\nother = [\n  \"std\",\n]\ndefault = [\"std\"]\nkit = []\n";
    assert!(feature_value(without, "default").is_some_and(|value| !value.contains("\"kit\"")));
    assert_eq!(feature_value(without, "kit").as_deref(), Some("[]"));
}

/// The kit of the programs crate holds `VerifiedFake`, which implements the seal of `VerifiedCall`: whoever turns `kit` on
/// outside the dev tables can make a parent out of a free text. The door crate is the one consumer of the programs crate.
#[test]
fn the_door_crate_takes_the_programs_kit_only_as_a_dev_dependency() {
    let programs = "fs-module-packages-programs";
    let door = workspace_manifests()
        .into_iter()
        .find(|path| path.ends_with("fs-module-packages-door/Cargo.toml"))
        .expect("the manifest of the door crate");
    let text = fs::read_to_string(&door).expect("the door manifest");
    assert_eq!(takes_the_kit(&text, programs), Vec::<String>::new());
    assert!(
        lines_in_tables(&text).iter().any(|(table, line)| {
            table == "[dev-dependencies]" && line.starts_with(programs) && line.contains("\"kit\"")
        }),
        "the door rows are expected to take the kit as a dev-dependency"
    );
}

#[test]
fn the_check_sees_a_door_that_takes_the_kit_with_the_verified_fake() {
    let programs = "fs-module-packages-programs";
    let bad_door = "[package]\nname = \"fs-module-packages-door\"\n\n[dependencies]\nfs-module-packages-programs = { version = \"0.1.0\", path = \"../fs-module-packages-programs\", features = [\"kit\"] }\n";
    let bad_door_table = "[dependencies.fs-module-packages-programs]\npath = \"../fs-module-packages-programs\"\nfeatures = [\"kit\"]\n";
    let bad_door_forward = "[features]\nfakes = [\"fs-module-packages-programs/kit\"]\n";
    let good_door = "[dependencies]\nfs-module-packages-programs = { path = \"../fs-module-packages-programs\" }\n\n[dev-dependencies]\nfs-module-packages-programs = { path = \"../fs-module-packages-programs\", features = [\"kit\"] }\n";
    assert_eq!(takes_the_kit(bad_door, programs).len(), 1);
    assert_eq!(takes_the_kit(bad_door_table, programs).len(), 1);
    assert_eq!(takes_the_kit(bad_door_forward, programs).len(), 1);
    assert_eq!(takes_the_kit(good_door, programs), Vec::<String>::new());
}
