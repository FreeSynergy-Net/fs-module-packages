//! Pattern: Test – each rule, through the one public decision.

mod common;

use std::cmp::Ordering;
use std::sync::Arc;

use common::{RPM, TAR, file, gates, machine, offer, release, signed, version};
use fs_kernel_registry::Keyed;
use fs_package::view::Release;
use fs_package::{Floor, OfferView, ReleaseOrder, ViewError};

/// `gate:code` of every refusal; `?` marks "could not be checked". Empty means admitted.
fn said(offer: &OfferView) -> Vec<String> {
    match gates().judge(offer, &machine()) {
        Ok(_) => Vec::new(),
        Err(refusals) => refusals
            .all()
            .iter()
            .map(|r| {
                let mark = if r.undecided { "?" } else { "" };
                format!("{}:{}{mark}", r.gate, r.reason.code())
            })
            .collect(),
    }
}

fn plain() -> OfferView {
    offer(vec![release("2.0.0", vec![file("2.0.0", TAR, 'a')])])
}

fn with(key: &str, value: &str) -> OfferView {
    let o = plain();
    match key {
        "fs:kind" => o.with_kind(value),
        _ => o.with_min_store(value),
    }
    .expect("a plain text")
}

#[test]
fn a_signed_program_is_admitted_with_its_file() {
    let offer = plain();
    let admitted = gates().judge(&offer, &machine()).expect("admitted");
    assert_eq!(admitted.package().as_str(), "net.example.tool");
    assert_eq!(admitted.version(), &version("2.0.0"));
    assert_eq!(admitted.digest(), &common::digest('a'));
}

#[test]
fn an_offer_without_release_is_coming_soon_and_has_no_file() {
    assert_eq!(
        said(&offer(Vec::new())),
        [
            "coming-soon:coming-soon",
            "no-file-for-this-machine:no-file-for-this-machine"
        ]
    );
}

#[test]
fn kinds() {
    for kind in ["program", "frontend", "component", "theme"] {
        assert!(said(&with("fs:kind", kind)).is_empty(), "{kind}");
    }
    for kind in ["server", "icon-theme"] {
        assert_eq!(said(&with("fs:kind", kind)), ["coming-soon:coming-soon"]);
    }
    for kind in ["driver", "", "program,theme", "Program"] {
        assert_eq!(
            said(&with("fs:kind", kind)),
            ["not-supported:not-supported"],
            "{kind}"
        );
    }
}

#[test]
fn min_store() {
    for fine in ["", "0.9.9", "1.0.0", "1.0.0-rc.1"] {
        assert!(said(&with("fs:min-store", fine)).is_empty(), "{fine}");
    }
    assert_eq!(
        said(&with("fs:min-store", "1.0.1")),
        ["needs-store:needs-store"]
    );
    for unreadable in [
        "2",
        "1.0",
        "26.11_6",
        "soon",
        " ",
        "99999999999999999999.0.0",
    ] {
        assert_eq!(
            said(&with("fs:min-store", unreadable)),
            ["needs-store:min-store-unreadable?"],
            "{unreadable}"
        );
    }
}

#[test]
fn a_module_version_outside_the_scheme_decides_nothing() {
    let machine = machine().with_store(version("26.11_6"));
    let refusals = gates()
        .judge(&with("fs:min-store", "0.1.0"), &machine)
        .expect_err("refused");
    assert_eq!(refusals.all()[0].reason.code(), "store-version-unreadable");
}

#[test]
fn the_module_version_is_the_one_of_this_package() {
    let own = fs_package::Machine::new(Vec::new()).store;
    assert_eq!(own.as_str(), env!("CARGO_PKG_VERSION"));
}

#[test]
fn a_file_nobody_could_check_is_refused() {
    let mut none = plain();
    none.releases[0].files[0].signature = None;
    assert_eq!(said(&none), ["unsigned:unsigned"]);

    let mut kind_none = plain();
    kind_none.releases[0].files[0].signature = Some(signed("none"));
    assert_eq!(said(&kind_none), ["unsigned:unsigned"]);

    let mut no_address = plain();
    no_address.releases[0].files[0]
        .signature
        .as_mut()
        .expect("signed")
        .url = Some(String::new());
    assert_eq!(said(&no_address), ["unsigned:unsigned"]);

    let mut unknown = plain();
    unknown.releases[0].files[0].signature = Some(signed("authenticode"));
    assert_eq!(said(&unknown), ["unsigned:signature-kind-unknown?"]);
}

#[test]
fn a_file_for_another_machine_only() {
    let other = offer(vec![release(
        "2.0.0",
        vec![file("2.0.0", "windows-msvc+x86_64+msi", 'a')],
    )]);
    assert_eq!(
        said(&other),
        ["no-file-for-this-machine:no-file-for-this-machine"]
    );
}

#[test]
fn every_reason_is_listed() {
    let mut o = with("fs:kind", "driver")
        .with_min_store("9.0.0")
        .expect("a plain text");
    o.releases[0].files[0].signature = None;
    assert_eq!(
        said(&o),
        [
            "needs-store:needs-store",
            "not-supported:not-supported",
            "unsigned:unsigned"
        ]
    );
}

#[test]
fn the_order_of_the_targets_wins_and_a_refused_file_gives_way_inside_one_release() {
    let mut both = offer(vec![release(
        "2.0.0",
        vec![file("2.0.0", TAR, 'a'), file("2.0.0", RPM, 'b')],
    )]);
    let first = gates().judge(&both, &machine()).expect("admitted");
    assert_eq!(first.digest(), &common::digest('b'));

    both.releases[0].files[1].signature = None;
    let second = gates().judge(&both, &machine()).expect("admitted");
    assert_eq!(second.digest(), &common::digest('a'));
}

#[test]
fn never_an_older_release_because_the_newest_is_refused() {
    let mut o = offer(vec![
        release("2.0.0", vec![file("2.0.0", TAR, 'a')]),
        release("1.0.0", vec![file("1.0.0", RPM, 'b')]),
    ]);
    o.releases[0].files[0].signature = None;
    assert_eq!(said(&o), ["unsigned:unsigned"]);
}

#[test]
fn an_older_release_serves_a_machine_the_newest_was_not_built_for() {
    let o = offer(vec![
        release("2.0.0", Vec::new()),
        release("1.0.0", vec![file("1.0.0", TAR, 'b')]),
    ]);
    let admitted = gates().judge(&o, &machine()).expect("admitted");
    assert_eq!(admitted.version(), &version("1.0.0"));
}

#[test]
fn a_file_that_names_another_package_or_version_is_refused() {
    let wrong_version = offer(vec![release("2.0.0", vec![file("1.0.0", TAR, 'a')])]);
    assert_eq!(said(&wrong_version), ["cell-matches-offer:file-mismatch?"]);

    let mut wrong_package = plain();
    wrong_package.releases[0].files[0].package =
        fs_package::view::Name::new("net.example.other").expect("name");
    assert_eq!(said(&wrong_package), ["cell-matches-offer:file-mismatch?"]);
}

#[test]
fn values_from_the_catalog_are_cleaned_in_a_reason() {
    // Control characters and long texts do not get into the view at all ...
    let hostile = format!("x\n\u{202E}y{}", "z".repeat(500));
    assert_eq!(plain().with_kind(&hostile), Err(ViewError::Text));
    assert_eq!(plain().with_min_store(&hostile), Err(ViewError::Text));
    // ... and what the view lets through (invisible direction marks, 64 characters) is cleaned in the reason.
    let marked = format!("x\u{202E}y{}", "z".repeat(50));
    let refusals = gates()
        .judge(&with("fs:kind", &marked), &machine())
        .expect_err("refused");
    let arg = &refusals.all()[0].reason.args()[0];
    assert!(arg.starts_with("xyz"));
    assert_eq!(arg.chars().count(), 52);
    let long = fs_package::Reason::new("not-supported").with(&"z".repeat(500));
    assert_eq!(long.args()[0].chars().count(), 128);
}

#[test]
fn a_reason_key_that_is_prose_is_not_shown() {
    assert_eq!(
        fs_package::Reason::new("Do this now!").code(),
        "reason-unreadable"
    );
}

/// Places only what is `MAJOR.MINOR.PATCH` on both sides.
struct Numbered;

impl Keyed for Numbered {
    fn key(&self) -> &'static str {
        "numbered"
    }
}

impl ReleaseOrder for Numbered {
    fn compare(&self, a: &Release, b: &Release) -> Ordering {
        a.as_str().cmp(b.as_str())
    }

    fn place(&self, a: &Release, b: &Release) -> Option<Ordering> {
        Some(a.strict()?.cmp(&b.strict()?))
    }
}

#[test]
fn nothing_at_or_below_what_is_installed() {
    for (installed, expected) in [
        ("1.9.0", None),
        ("2.0.0", Some("not-newer")),
        ("10.0.0", Some("not-newer")),
        ("1.9p1", Some("versions-not-ordered")),
    ] {
        let floor = Floor::new(version(installed), Arc::new(Numbered));
        let judged = gates().judge(&plain(), &machine().above(floor)).map(|_| ());
        let why = judged.map_err(|r| {
            let all = r.all();
            assert_eq!(all[0].gate, "no-downgrade");
            all[0].reason.code()
        });
        assert_eq!(why.err(), expected, "{installed}");
    }
}
