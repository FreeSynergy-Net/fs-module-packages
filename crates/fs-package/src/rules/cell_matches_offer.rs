//! Pattern: Strategy – refuses a file that says it is something else than the entry it stands in.

use fs_kernel_registry::Keyed;

use crate::{Gate, Reason, Ruling, Subject};

/// `cell-matches-offer`: the cell of the file names the package of the offer, the version of the release and a target
/// of this machine. Anything else is not trusted to be either.
#[derive(Debug, Clone, Copy, Default)]
pub struct CellMatchesOffer;

impl Keyed for CellMatchesOffer {
    fn key(&self) -> &'static str {
        "cell-matches-offer"
    }
}

impl Gate for CellMatchesOffer {
    fn ask(&self, subject: &Subject<'_>) -> Ruling {
        let Some(candidate) = subject.candidate else {
            return Ruling::Pass;
        };
        let file = candidate.file;
        if file.package == subject.offer.name
            && file.version == candidate.release.version
            && subject.machine.targets.contains(&file.target)
        {
            Ruling::Pass
        } else {
            Ruling::CannotDecide(Reason::new("file-mismatch"))
        }
    }
}
