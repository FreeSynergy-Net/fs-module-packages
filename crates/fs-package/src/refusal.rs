//! Pattern: Value object – the collected "no" of the gates.

use crate::Reason;

/// One "no": which gate, why, and whether it could check at all.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Refusal {
    /// The key of the gate.
    pub gate: String,
    /// Why.
    pub reason: Reason,
    /// True when the gate could not check: say "could not be checked", not the reason as a fact.
    pub undecided: bool,
}

impl Refusal {
    /// A checked "no".
    #[must_use]
    pub fn refused(gate: &str, reason: Reason) -> Self {
        Self {
            gate: gate.to_owned(),
            reason,
            undecided: false,
        }
    }

    /// A "no" because the check was not possible.
    #[must_use]
    pub fn undecided(gate: &str, reason: Reason) -> Self {
        Self {
            gate: gate.to_owned(),
            reason,
            undecided: true,
        }
    }
}

/// All refusals of one judgement. Never empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusals(Vec<Refusal>);

impl Refusals {
    /// `None` for an empty list.
    pub(crate) fn of(all: Vec<Refusal>) -> Option<Self> {
        (!all.is_empty()).then_some(Self(all))
    }

    /// The list, or `otherwise` alone when it is empty.
    pub(crate) fn at_least(mut all: Vec<Refusal>, otherwise: Refusal) -> Self {
        if all.is_empty() {
            all.push(otherwise);
        }
        Self(all)
    }

    /// All of them, in the key order of the gates; a refusal of the fold itself comes last.
    #[must_use]
    pub fn all(&self) -> &[Refusal] {
        &self.0
    }
}
