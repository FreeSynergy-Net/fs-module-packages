//! Pattern: Golden list test - every word the module says exists in BOTH languages in the sources `texts/en.mf2` and
//! `texts/de.mf2`, and the message is the word's name when one is missing.
//!
//! Plain: it reads the two files only (no packer, no loader, no git source). It replaces the check of the deleted
//! `packed_texts.rs` that every word is said in en and de. The code keeps no list of its word keys, so the words are the
//! codes written as `Reason::new("..")` or `reason("..", ..)` in the sources of the two crates, plus the words the code
//! builds from a match or a table (listed here by name).
//!
//! Mutation, by hand: deleting any one `packages.why.*` line from `texts/de.mf2` (or from `texts/en.mf2`) makes
//! `every_word_has_a_line_in_both_languages` or `both_files_hold_the_same_words` fail and name that word.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const EN: &str = include_str!("../../../texts/en.mf2");
const DE: &str = include_str!("../../../texts/de.mf2");

/// Words the code names without a `Reason::new("..")` literal: the answers of the catalog link (`neighbour::word`), the
/// password question (`why::AUTHORISATION`), the refusal of a file signed for another purpose, and the note of an adoption.
const BUILT: [&str; 8] = [
    "catalog-offer-unreachable",
    "catalog-not-read",
    "catalog-offer-unknown",
    "catalog-offer-broken",
    "authorisation-dismissed",
    "authorisation-denied",
    "signature-purpose",
    "adopts",
];

/// `id = sentence` lines of a file; a comment or an empty line is no word.
fn lines(file: &str) -> BTreeMap<String, String> {
    let mut words = BTreeMap::new();
    for line in file.lines().filter(|l| !l.starts_with('#')) {
        if let Some((id, sentence)) = line.split_once(" = ") {
            words.insert(id.trim().to_owned(), sentence.trim().to_owned());
        }
    }
    words
}

/// Every code written as `Reason::new("..")` or `reason("..", ..)` in the sources of both crates.
fn written() -> BTreeSet<String> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut codes = BTreeSet::new();
    for krate in ["fs-package", "fs-package-service"] {
        let mut folders = vec![crates.join(krate).join("src")];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    for start in ["Reason::new(\"", " reason(\"", "(reason(\""] {
                        for piece in text.split(start).skip(1) {
                            let code = piece.split('"').next().unwrap_or_default();
                            // Not a code: a placeholder in a comment (`..`).
                            if !code.is_empty()
                                && code.chars().all(|c| c.is_ascii_lowercase() || c == '-')
                            {
                                codes.insert(code.to_owned());
                            }
                        }
                    }
                }
            }
        }
    }
    codes
}

#[test]
fn every_word_has_a_line_in_both_languages() {
    let (en, de) = (lines(EN), lines(DE));
    let found = written();
    assert!(found.len() > 40, "the scan found too few codes: {found:?}");
    let all = found.iter().map(String::as_str).chain(BUILT);
    for code in all {
        let id = format!("packages.why.{code}");
        for (tag, words) in [("en", &en), ("de", &de)] {
            let said = words.get(&id).map_or("", String::as_str);
            assert!(!said.is_empty(), "{tag}: the word {id} is missing or empty");
        }
    }
}

#[test]
fn both_files_hold_the_same_words() {
    let (en, de) = (lines(EN), lines(DE));
    assert!(en.len() > 60, "too few words read: {}", en.len());
    for (id, said) in &en {
        assert!(!said.is_empty(), "en: the word {id} is empty");
        assert!(de.contains_key(id), "de: the word {id} is missing");
    }
    for (id, said) in &de {
        assert!(!said.is_empty(), "de: the word {id} is empty");
        assert!(en.contains_key(id), "en: the word {id} is missing");
    }
}

/// Every state a package row says has its word and its one-line meaning, in both languages.
#[test]
fn every_package_state_has_a_word_and_a_meaning_in_both_languages() {
    let (en, de) = (lines(EN), lines(DE));
    for state in fs_package_service::PACKAGE_STATES {
        for id in [
            format!("enum-package-state-{state}"),
            format!("enum-package-state-{state}-meaning"),
        ] {
            for (tag, words) in [("en", &en), ("de", &de)] {
                let said = words.get(&id).map_or("", String::as_str);
                assert!(!said.is_empty(), "{tag}: the word {id} is missing or empty");
            }
        }
    }
}

/// Every command that takes something away asks first, with a question that is a word in both languages.
#[test]
fn every_deleting_command_asks_a_question_that_is_a_word() {
    let (en, de) = (lines(EN), lines(DE));
    let file: serde_json::Value =
        serde_json::from_str(include_str!("../../../catalog/commands.json")).expect("json");
    let mut asked = 0;
    for one in file["commands"].as_array().expect("a list") {
        if one["access"] != "delete" {
            continue;
        }
        let question = one["question"].as_str();
        assert!(question.is_some(), "{} has no question", one["capability"]);
        let question = question.unwrap_or_default();
        for (tag, words) in [("en", &en), ("de", &de)] {
            let said = words.get(question).map_or("", String::as_str);
            assert!(
                !said.is_empty(),
                "{tag}: the question {question} is missing or empty"
            );
        }
        asked += 1;
    }
    assert!(asked > 0, "no deleting command found");
}
