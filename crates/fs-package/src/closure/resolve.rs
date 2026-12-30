//! Pattern: Graph walk – the walk of the closure over the caller's source, its order and the judgement of every member (the
//! guarantees are listed in the module above).

use std::ops::Range;

use super::components::components;
use super::refusal::ClosureRefusal;
use crate::view::Name;
use crate::{Admitted, Gates, Machine, OfferView};

/// Most members of one closure: the steps one install plan takes.
pub const MAX_MEMBERS: usize = fs_core_os::MAX_STEPS;

/// The offer that was asked for and everything it requires, in dependency order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Closure {
    members: Vec<OfferView>,
    groups: Vec<Range<usize>>,
    root: usize,
}

impl Closure {
    /// The closure of `root`: every offer it requires, transitively, each asked of `lookup` once by its offer id.
    ///
    /// # Errors
    /// [`ClosureRefusal::NotOffered`] (the first name in walk order that `lookup` does not answer with an offer of that name),
    /// [`ClosureRefusal::TooLarge`] (more than [`MAX_MEMBERS`]).
    pub fn resolve(
        root: OfferView,
        mut lookup: impl FnMut(&Name) -> Option<OfferView>,
    ) -> Result<Self, ClosureRefusal> {
        let mut found = vec![root];
        let mut edges: Vec<Vec<usize>> = Vec::new();
        let mut at = 0;
        while at < found.len() {
            let wanted = found[at].requires.clone();
            let mut points = Vec::with_capacity(wanted.len());
            for name in wanted {
                let index = if let Some(known) = found.iter().position(|m| m.name == name) {
                    known
                } else {
                    if found.len() >= MAX_MEMBERS {
                        return Err(ClosureRefusal::TooLarge);
                    }
                    let offer = lookup(&name)
                        .filter(|offer| offer.name == name)
                        .ok_or_else(|| ClosureRefusal::NotOffered {
                            required_by: found[at].name.clone(),
                            missing: name.clone(),
                        })?;
                    found.push(offer);
                    found.len() - 1
                };
                // an offer that names itself adds nothing
                if index != at {
                    points.push(index);
                }
            }
            edges.push(points);
            at += 1;
        }
        let mut slots: Vec<Option<OfferView>> = found.into_iter().map(Some).collect();
        let (mut members, mut groups, mut root) = (Vec::new(), Vec::new(), 0);
        for group in components(&edges) {
            let start = members.len();
            for node in group {
                if node == 0 {
                    root = members.len();
                }
                members.extend(slots[node].take());
            }
            groups.push(start..members.len());
        }
        Ok(Self {
            members,
            groups,
            root,
        })
    }

    /// Every member, in dependency order (the order of the steps of the one plan).
    #[must_use]
    pub fn members(&self) -> &[OfferView] {
        &self.members
    }

    /// The strongly connected groups, in dependency order; a group of more than one member is a cycle.
    pub fn groups(&self) -> impl Iterator<Item = &[OfferView]> {
        self.groups.iter().map(|range| &self.members[range.clone()])
    }

    /// The offer that was asked for.
    #[must_use]
    pub fn root(&self) -> &OfferView {
        &self.members[self.root]
    }

    /// The gates about every member, in member order; all must pass.
    ///
    /// # Errors
    /// [`ClosureRefusal::GateRefused`] for the first member any gate refuses (its first refusal).
    pub fn judge<'c>(
        &'c self,
        gates: &Gates,
        machine: &Machine,
    ) -> Result<Vec<Admitted<'c>>, ClosureRefusal> {
        self.members
            .iter()
            .enumerate()
            .map(|(index, offer)| {
                gates.judge(offer, machine).map_err(|refusals| {
                    let first = &refusals.all()[0];
                    ClosureRefusal::GateRefused {
                        member: offer.name.clone(),
                        root: index == self.root,
                        gate: first.gate.clone(),
                        reason: first.reason.clone(),
                    }
                })
            })
            .collect()
    }
}
