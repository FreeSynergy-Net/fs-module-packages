//! Pattern: Golden list test - every code the module can give as a reason has a sentence of its own in en and de, and the
//! sentences of a cancel and of a refused or closed password question are what the person hears.

use std::collections::BTreeSet;
use std::path::Path;

use fs_kernel_types::{BasicValue as _, Language, LanguageChain};
use fs_package::Reason;

use super::{of_job, reason};
use crate::jobs::Progress;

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

fn sentences(code: &str, args: &[&str]) -> (String, String) {
    // `Reason::new` takes a static word: the codes of the sources are leaked once for the test.
    let word: &'static str = Box::leak(code.to_owned().into_boxed_str());
    let mut why = Reason::new(word);
    for value in args {
        why = why.with(value);
    }
    let value = reason(&why, "tasks");
    let say = |tag: &str| {
        let chain = LanguageChain::new(vec![Language::parse(tag).unwrap()]);
        value.text_map.show(&chain).value().map(|t| t.canonical())
    };
    let (en, de) = (say("en"), say("de"));
    assert_eq!(
        Some(value.text.clone()),
        en.clone(),
        "{code}: plain is English"
    );
    (en.unwrap_or_default(), de.unwrap_or_default())
}

#[test]
fn every_code_of_the_sources_has_its_own_sentence_in_both_languages() {
    let codes = written();
    assert!(codes.len() > 40, "the scan found too few codes: {codes:?}");
    for code in &codes {
        let (en, de) = sentences(code, &["x"]);
        let general = sentences("no-such-code-at-all", &["x"]);
        assert!(
            !en.is_empty() && !de.is_empty(),
            "{code}: no sentence in both languages"
        );
        assert!(
            (en.clone(), de.clone()) != general || code == "unresolved",
            "{code}: only the general sentence"
        );
    }
}

#[test]
fn a_gate_refusal_says_the_sentence_of_its_code() {
    for code in [
        "coming-soon",
        "needs-store",
        "no-file-for-this-machine",
        "not-supported",
        "unsigned",
        "file-mismatch",
        "not-newer",
    ] {
        let job = Progress::Failed(format!("refused gate {code} x"));
        let (en, de) = sentences(code, &["x"]);
        let value = of_job(&job, "tasks");
        assert_eq!(value.path, "why");
        assert_eq!(value.text, en, "{code}");
        assert_ne!(de, "");
        assert_ne!(
            value.text,
            sentences("refused", &[]).0,
            "{code}: not the general refusal"
        );
    }
}

#[test]
fn a_cancel_a_closed_and_a_refused_password_question_each_say_their_own_sentence() {
    let cancelled = of_job(&Progress::Cancelled, "tasks");
    assert_eq!(cancelled.text, sentences("cancelled", &[]).0);
    for (detail, code) in [
        ("dnf 126: boom", "authorisation-dismissed"),
        ("dnf 127: boom", "authorisation-denied"),
    ] {
        let failed = Progress::Failed(format!("system failed {detail}"));
        let value = of_job(&failed, "tasks");
        assert_eq!(value.text, sentences(code, &[]).0, "{detail}");
        assert!(!sentences(code, &[]).1.is_empty(), "{code} in German");
    }
    assert_eq!(of_job(&Progress::Done, "tasks").text, "");
}
