//! The rows of `origin` against pretended answers of `rpm`: a v4 key id, a v6 fingerprint, several signatures, instances that disagree,
//! text that does not parse, a failing program. The repository is never asked.
//!
//! Pattern: Test Double. Written with AI help (Claude Sonnet 5.5).
use fs_lib_system_program::Ended;
use fs_module_packages_system::{Fingerprint, KeyId, Origin, PackageSystem as _, SignatureClaim};

use crate::origin::{BOUND, read};
use crate::test_kit::{Bench, name};

const ID: &str = "RSA/SHA512, Wed Dec 23 03:43:04 2026, Key ID 2134001a0c2f46c8";
const FULL: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

/// One pretended answer: exit code and output; `None`: the program says the tag does not exist.
type Answer = Option<(i32, String)>;

/// What the pretended system answers to the two questions of the signatures.
#[derive(Default)]
pub(crate) struct Says {
    /// `rpm -q --qf <pgpsig, rpm 6> -- name`.
    pub(crate) new: Answer,
    /// `rpm -q --qf <pgpsig, rpm 4> -- name`.
    pub(crate) old: Answer,
}

pub(crate) fn answer(says: &Says, program: &str, args: &[&str]) -> Option<Ended> {
    let old = args.iter().any(|a| a.contains("RSAHEADER"));
    let new = args.iter().any(|a| a.contains("OPENPGP"));
    (program == "/usr/bin/rpm" && (old || new)).then(|| {
        let (code, out) = (if new { &says.new } else { &says.old })
            .clone()
            .unwrap_or((1, String::new()));
        Ended::new(Some(code), &out, "error: incorrect format: unknown tag")
    })
}

fn ask(bench: &Bench) -> Origin {
    bench.object.system().origin(&name()).expect("answered")
}

fn says(bench: &Bench, new: Answer, old: Answer) {
    bench.set(|s| s.origin = Says { new, old });
}

fn key(text: &str) -> SignatureClaim {
    SignatureClaim::KeyId(KeyId::parse(text).unwrap())
}

fn known(signatures: Vec<SignatureClaim>) -> Origin {
    Origin::Known {
        signatures,
        repo: None,
    }
}

#[test]
fn a_v6_fingerprint_and_several_signatures_are_read() {
    let bench = Bench::new();
    let out =
        format!("@tasks\n{ID}\nEdDSA/SHA512, Wed Dec 23 03:43:47 2026, Key fingerprint {FULL}\n");
    says(&bench, Some((0, out)), None);
    let full = SignatureClaim::Fingerprint(Fingerprint::parse(FULL).unwrap());
    let origin = known(vec![full, key("2134001a0c2f46c8")]);
    assert_eq!(ask(&bench), origin);
    assert!(origin.signed_by(&Fingerprint::parse(FULL).unwrap()));
    // upper-case hex is the same id
    let upper = "@tasks\nRSA/SHA256, Thu Jul 16 01:19:54 2026, Key ID 655A4B02F577861E\n";
    says(&bench, Some((0, upper.into())), None);
    assert_eq!(ask(&bench), known(vec![key("655a4b02f577861e")]));
}

#[test]
fn instances_that_do_not_agree_on_the_signer_are_unknown() {
    let bench = Bench::new();
    let other = ID.replace("2134001a0c2f46c8", "655a4b02f577861e");
    for out in [
        format!("@tasks\n{ID}\n@tasks\n{other}\n"),
        format!("@tasks\n{ID}\n@tasks\n(none)\n"),
        format!("@tasks\n{ID}\n@taskz\n{ID}\n"),
    ] {
        says(&bench, Some((0, out.clone())), None);
        assert_eq!(ask(&bench), Origin::Unknown, "{out:?}");
    }
    says(
        &bench,
        Some((0, format!("@tasks\n{ID}\n@tasks\n{ID}\n"))),
        None,
    );
    assert!(matches!(ask(&bench), Origin::Known { .. }));
}

#[test]
fn what_cannot_be_read_is_unknown() {
    let bench = Bench::new();
    let bad = [
        "",
        "@tasks\n",
        "@tasks\n(none)\n",
        "@tasks\nRSA/SHA256, Thu Jul 16 01:19:54 2026, Key ID 655a4b02f57786\n",
        "@tasks\nRSA/SHA256, Thu Jul 16 01:19:54 2026, Key ID 655a4b02f577861e extra\n",
        "@tasks\nRSA/SHA256, Do Jul 16 01:19:54 2026, Schluessel-ID 655a4b02f577861e\n",
        "@tasks\nKey ID 655a4b02f577861g\n",
        "655a4b02f577861e\n",
        "Key ID 655a4b02f577861e\n@tasks\n",
        "@other\nRSA/SHA256, Thu Jul 16 01:19:54 2026, Key ID 655a4b02f577861e\n",
        "garbage\n",
    ];
    for out in bad {
        says(&bench, Some((0, out.into())), None);
        assert_eq!(ask(&bench), Origin::Unknown, "{out:?}");
        assert!(
            read(out, &name()).map_or(true, |found| found.is_empty()),
            "{out:?}"
        );
    }
    // a failing question, and a tag the system does not know
    says(&bench, Some((2, format!("@tasks\n{ID}\n"))), None);
    assert_eq!(ask(&bench), Origin::Unknown);
    says(&bench, None, None);
    assert_eq!(ask(&bench), Origin::Unknown);
    let long = format!("@tasks\n{ID}\n{}", "x\n".repeat(BOUND));
    says(&bench, Some((0, long)), None);
    assert_eq!(ask(&bench), Origin::Unknown);
    assert!(bench.as_root().is_empty() && bench.clean());
}

#[test]
fn rpm_4_is_asked_with_the_header_signatures_when_the_tag_is_unknown_or_names_nothing() {
    let bench = Bench::new();
    let old = format!("@tasks\n{ID}\n(none)\n");
    for new in [
        None,
        Some((0, String::new())),
        Some((0, "@tasks\n(none)\n".into())),
    ] {
        says(&bench, new.clone(), Some((0, old.clone())));
        assert_eq!(ask(&bench), known(vec![key("2134001a0c2f46c8")]), "{new:?}");
    }
    // both say nothing: unknown
    says(
        &bench,
        Some((0, String::new())),
        Some((0, "@tasks\n(none)\n(none)\n".into())),
    );
    assert_eq!(ask(&bench), Origin::Unknown);
    // an answer that cannot be trusted (instances disagree) is final: the old tags are not asked
    let other = ID.replace("2134001a0c2f46c8", "655a4b02f577861e");
    let split = format!("@tasks\n{ID}\n@tasks\n{other}\n");
    says(&bench, Some((0, split)), Some((0, old)));
    assert_eq!(ask(&bench), Origin::Unknown);
}

#[test]
fn the_exact_name_stands_after_the_marker_and_dnf_is_never_started() {
    let bench = Bench::new();
    says(&bench, Some((0, format!("@tasks\n{ID}\n"))), None);
    assert_eq!(ask(&bench), known(vec![key("2134001a0c2f46c8")]));
    let calls = bench.calls();
    assert!(calls.iter().all(|c| !c.program.contains("dnf")));
    let rpm = calls
        .iter()
        .find(|c| c.args.iter().any(|a| a.contains("OPENPGP")))
        .unwrap();
    assert_eq!(rpm.program, "/usr/bin/rpm");
    assert_eq!(rpm.args[rpm.args.len() - 2..], ["--", "tasks"]);
    assert_eq!(bench.as_root().len(), 0);
}
