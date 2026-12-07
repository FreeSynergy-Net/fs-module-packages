//! Pattern: Strategy – refuses an offer without a file for this machine.

use fs_kernel_catalogs::registry::Keyed;

use crate::{Gate, Reason, Ruling, Subject};

/// `no-file-for-this-machine`: no release has a file for any target of the machine.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoFileForThisMachine;

impl Keyed for NoFileForThisMachine {
    fn key(&self) -> &'static str {
        "no-file-for-this-machine"
    }
}

impl Gate for NoFileForThisMachine {
    fn ask(&self, subject: &Subject<'_>) -> Ruling {
        if subject.candidate.is_some() {
            Ruling::Pass
        } else {
            Ruling::Refuse(Reason::new("no-file-for-this-machine"))
        }
    }
}
