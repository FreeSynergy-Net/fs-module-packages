//! Pattern: Test – the closure of an offer: a chain, a diamond, the cycle of the people install, a missing offer, a closure that is
//! too large and a member the gates refuse, each through the one public walk and the one public judgement.

mod common;

use std::collections::BTreeMap;

use common::{RPM, digest, gates, machine, signed, version};
use fs_operator_signature_openpgp::NAME;
use fs_package::view::{FileView, Name, ReleaseView, Target};
use fs_package::{Closure, ClosureRefusal, MAX_MEMBERS, OfferView, ViewError};

fn named(text: &str) -> Name {
    Name::new(text).expect("name")
}

/// An offer `id` with one signed rpm file of `1.0.0` that requires `requires`, in that order.
fn offer(id: &str, requires: &[&str]) -> OfferView {
    let file = FileView::new(
        named(id),
        version("1.0.0"),
        Target::parse(RPM).expect("target"),
        digest('a'),
        1,
    )
    .signed(signed(NAME));
    let release = ReleaseView::new(version("1.0.0"))
        .with_file(file)
        .expect("one file");
    requires.iter().fold(
        OfferView::new(named(id))
            .with_release(release)
            .expect("one release"),
        |offer, wanted| offer.with_requirement(named(wanted)).expect("plain"),
    )
}

/// A source of offers by id.
struct Source(BTreeMap<String, OfferView>);

impl Source {
    fn of(offers: Vec<OfferView>) -> Self {
        Self(
            offers
                .into_iter()
                .map(|o| (o.name.as_str().to_owned(), o))
                .collect(),
        )
    }

    fn closure(&self, root: &str) -> Result<Closure, ClosureRefusal> {
        Closure::resolve(self.0[root].clone(), |name| {
            self.0.get(name.as_str()).cloned()
        })
    }
}

fn names(closure: &Closure) -> Vec<&str> {
    closure.members().iter().map(|m| m.name.as_str()).collect()
}

fn groups(closure: &Closure) -> Vec<Vec<&str>> {
    closure
        .groups()
        .map(|g| g.iter().map(|m| m.name.as_str()).collect())
        .collect()
}

#[test]
fn a_chain_comes_dependency_first() {
    let source = Source::of(vec![
        offer("a", &["b"]),
        offer("b", &["c"]),
        offer("c", &[]),
    ]);
    let closure = source.closure("a").expect("closure");
    assert_eq!(names(&closure), ["c", "b", "a"]);
    assert_eq!(groups(&closure), [vec!["c"], vec!["b"], vec!["a"]]);
    assert_eq!(closure.root().name.as_str(), "a");
    let admitted = closure.judge(&gates(), &machine()).expect("all pass");
    let packages: Vec<&str> = admitted.iter().map(|a| a.package().as_str()).collect();
    assert_eq!(packages, ["c", "b", "a"]);
}

#[test]
fn a_diamond_holds_the_shared_offer_once_and_in_a_stable_order() {
    let source = Source::of(vec![
        offer("top", &["left", "right"]),
        offer("left", &["base"]),
        offer("right", &["base"]),
        offer("base", &[]),
    ]);
    let first = source.closure("top").expect("closure");
    assert_eq!(names(&first), ["base", "left", "right", "top"]);
    // the same source gives the same order
    assert_eq!(first, source.closure("top").expect("closure"));
}

#[test]
fn the_people_cycle_is_one_group_and_the_whole_closure_is_one_set() {
    let shared_folders = "fs-shared-folders";
    let source = Source::of(vec![
        offer(
            "fs-people",
            &[
                "fs-module-person",
                "fs-frontend-people-people-manager",
                "fs-starter",
            ],
        ),
        offer(
            "fs-frontend-people-people-manager",
            &["fs-people", shared_folders],
        ),
        offer("fs-module-person", &["fs-starter", shared_folders]),
        offer("fs-starter", &["fs-module-settings", shared_folders]),
        offer("fs-module-settings", &["fs-module-person", shared_folders]),
        offer(shared_folders, &[]),
    ]);
    let closure = source.closure("fs-people").expect("cycles are legal");
    assert_eq!(
        groups(&closure),
        [
            vec![shared_folders],
            vec!["fs-module-person", "fs-starter", "fs-module-settings"],
            vec!["fs-people", "fs-frontend-people-people-manager"],
        ]
    );
    assert_eq!(closure.members().len(), 6);
    assert_eq!(closure.root().name.as_str(), "fs-people");
    assert_eq!(
        closure.judge(&gates(), &machine()).expect("all pass").len(),
        6
    );
}

#[test]
fn a_required_offer_the_source_does_not_know_refuses_the_whole_closure() {
    let source = Source::of(vec![offer("a", &["b"]), offer("b", &["ghost"])]);
    let no = source.closure("a").unwrap_err();
    assert_eq!(no.code(), "requirement-not-offered");
    assert_eq!(no.detail().as_deref(), Some("b requires ghost"));
    // a source that answers with another offer than the one asked for is no answer
    let liar = Closure::resolve(offer("a", &["b"]), |_| Some(offer("c", &[]))).unwrap_err();
    assert_eq!(liar.code(), "requirement-not-offered");
}

#[test]
fn a_closure_over_the_steps_of_one_plan_is_refused_before_the_source_is_asked_again() {
    let ids: Vec<String> = (0..=MAX_MEMBERS).map(|n| format!("m{n:02}")).collect();
    // a chain m00 -> m01 -> ... -> m32: 33 members
    let offers = ids.iter().enumerate().map(|(n, id)| {
        let next: Vec<&str> = ids.get(n + 1).map(String::as_str).into_iter().collect();
        offer(id, &next)
    });
    let source = Source::of(offers.collect());
    let mut asked = 0;
    let no = Closure::resolve(source.0["m00"].clone(), |name| {
        asked += 1;
        source.0.get(name.as_str()).cloned()
    })
    .unwrap_err();
    assert_eq!(no, ClosureRefusal::TooLarge);
    assert_eq!((no.code(), no.detail()), ("closure-too-large", None));
    assert_eq!(asked, MAX_MEMBERS - 1);
    // exactly MAX_MEMBERS is one plan
    assert_eq!(
        source.closure("m01").expect("fits").members().len(),
        MAX_MEMBERS
    );
}

#[test]
fn a_member_the_gates_refuse_refuses_all_and_names_the_member_and_its_first_gate() {
    let mut unsupported = offer("b", &[]);
    unsupported = unsupported.with_kind("no-such-kind").expect("text");
    let source = Source::of(vec![offer("a", &["b"]), unsupported]);
    let closure = source.closure("a").expect("closure");
    let no = closure.judge(&gates(), &machine()).unwrap_err();
    assert_eq!(no.code(), "requirement-gate-refused");
    assert_eq!(
        no.detail().as_deref(),
        Some("b: not-supported: not-supported")
    );
    // the asked offer itself keeps the code of a single install
    let alone = Source::of(vec![
        offer("a", &[]).with_kind("no-such-kind").expect("text"),
    ]);
    let no = alone
        .closure("a")
        .expect("closure")
        .judge(&gates(), &machine())
        .unwrap_err();
    assert_eq!(no.code(), "gates-refused");
}

#[test]
fn a_requirement_is_listed_once_and_bounded() {
    let twice = offer("a", &["b"]).with_requirement(named("b"));
    assert_eq!(twice, Err(ViewError::Doubled));
    let full = (0..MAX_MEMBERS).fold(offer("a", &[]), |o, n| {
        o.with_requirement(named(&format!("r{n}"))).expect("room")
    });
    assert_eq!(
        full.with_requirement(named("one-more")),
        Err(ViewError::TooMany)
    );
}
