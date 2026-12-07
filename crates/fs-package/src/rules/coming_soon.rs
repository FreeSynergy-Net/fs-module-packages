//! Pattern: Strategy – refuses an offer that is only announced.

use std::sync::Arc;

use fs_kernel_catalogs::registry::Keyed;

use super::kind_of;
use crate::{Gate, Kinds, Reason, Ruling, Subject};

/// `coming-soon`: no release at all, or a kind that is announced and cannot be installed yet.
pub struct ComingSoon {
    kinds: Arc<Kinds>,
}

impl ComingSoon {
    /// With the kinds of this module.
    #[must_use]
    pub fn new(kinds: Arc<Kinds>) -> Self {
        Self { kinds }
    }
}

impl Keyed for ComingSoon {
    fn key(&self) -> &'static str {
        "coming-soon"
    }
}

impl Gate for ComingSoon {
    fn ask(&self, subject: &Subject<'_>) -> Ruling {
        if subject.offer.releases.is_empty() || self.kinds.only_announced(kind_of(subject.offer)) {
            Ruling::Refuse(Reason::new("coming-soon"))
        } else {
            Ruling::Pass
        }
    }
}
