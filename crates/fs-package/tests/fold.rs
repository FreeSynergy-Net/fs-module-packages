//! Pattern: Test – the registry and the fold: the standard gates are the only way in, more gates only take away.

mod common;

use common::{TAR, file, gates, machine, offer, release};
use fs_kernel_catalogs::registry::{Keyed, Refused};
use fs_kernel_catalogs::software::Offer;
use fs_package::{Gate, Reason, Ruling, Subject};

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

#[test]
fn no_standard_gate_can_be_replaced_by_a_friendlier_one() {
    let mut gates = gates();
    for key in [
        "coming-soon",
        "needs-store",
        "no-file-for-this-machine",
        "not-supported",
        "unsigned",
    ] {
        assert_eq!(
            gates.add(Box::new(Says(key, Ruling::Pass))),
            Err(Refused::Taken(key.to_owned()))
        );
    }
    let mut unsigned = plain();
    unsigned.releases[0].artifacts[0].signature = None;
    assert!(gates.judge(&unsigned, &machine()).is_err());
}

#[test]
fn one_more_gate_is_asked_and_can_only_take_away() {
    assert!(gates().judge(&plain(), &machine()).is_ok());
    for ruling in [
        Ruling::Refuse(Reason::new("not-today")),
        Ruling::CannotDecide(Reason::new("not-today")),
    ] {
        let mut gates = gates();
        gates.add(Box::new(Says("extra", ruling))).expect("new key");
        let offer = plain();
        let refusals = gates.judge(&offer, &machine()).expect_err("refused");
        assert_eq!(refusals.all()[0].gate, "extra");
    }
}

#[test]
fn a_passing_extra_gate_opens_nothing() {
    let mut gates = gates();
    gates
        .add(Box::new(Says("extra", Ruling::Pass)))
        .expect("new key");
    let nothing = offer(Vec::new());
    assert!(gates.judge(&nothing, &machine()).is_err());
}
