//! Pattern: Test – the registry and the fold: nothing missing may allow anything.

mod common;

use common::{TAR, file, gates, machine, offer, release};
use fs_kernel_catalogs::registry::{Keyed, Registry};
use fs_kernel_catalogs::software::Offer;
use fs_package::{Gate, Gates, REQUIRED, Reason, Ruling, Subject, rules};

struct Says(&'static str, Ruling);

impl Keyed for Says {
    fn key(&self) -> &'static str {
        self.0
    }
}

impl Gate for Says {
    fn ask(&self, _: &Subject<'_>) -> Ruling {
        self.1.clone()
    }
}

fn plain() -> Offer {
    offer(vec![release("2.0.0", vec![file("2.0.0", TAR, 'a')])])
}

fn passing(keys: &[&'static str]) -> Registry<dyn Gate> {
    let mut registry: Registry<dyn Gate> = Registry::new();
    for key in keys {
        registry
            .register(Box::new(Says(key, Ruling::Pass)))
            .expect("one key each");
    }
    registry
}

#[test]
fn an_empty_registry_allows_nothing() {
    let refusals = Gates::new(Registry::new())
        .judge(&plain(), &machine())
        .expect_err("refused");
    let missing: Vec<&str> = refusals.all().iter().map(|r| r.gate.as_str()).collect();
    assert_eq!(missing, REQUIRED);
    assert!(
        refusals
            .all()
            .iter()
            .all(|r| r.undecided && r.reason.code() == "gate-missing")
    );
}

#[test]
fn each_required_gate_is_missed() {
    for left_out in REQUIRED {
        let keys: Vec<&'static str> = REQUIRED.into_iter().filter(|k| *k != left_out).collect();
        let refusals = Gates::new(passing(&keys))
            .judge(&plain(), &machine())
            .expect_err("refused");
        assert_eq!(refusals.all().len(), 1);
        assert_eq!(refusals.all()[0].gate, left_out);
    }
}

#[test]
fn the_standard_registry_holds_exactly_the_required_keys() {
    let registry = rules::standard(common::announced(), common::kinds(), common::verifiers())
        .expect("five keys");
    assert_eq!(registry.keys().collect::<Vec<_>>(), REQUIRED);
}

#[test]
fn without_a_file_there_is_no_token_even_when_every_gate_passes() {
    let refusals = Gates::new(passing(&REQUIRED))
        .judge(&offer(Vec::new()), &machine())
        .expect_err("refused");
    assert_eq!(refusals.all()[0].reason.code(), "no-candidate");
}

#[test]
fn a_sixth_gate_is_asked_and_can_only_take_away() {
    assert!(gates().judge(&plain(), &machine()).is_ok());
    for ruling in [
        Ruling::Refuse(Reason::new("not-today")),
        Ruling::CannotDecide(Reason::new("not-today")),
    ] {
        let mut registry = passing(&REQUIRED);
        registry
            .register(Box::new(Says("extra", ruling)))
            .expect("new key");
        let refusals = Gates::new(registry)
            .judge(&plain(), &machine())
            .expect_err("refused");
        assert_eq!(refusals.all()[0].gate, "extra");
    }
}
