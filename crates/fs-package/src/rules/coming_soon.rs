//! Pattern: Strategy – refuses an offer that is only announced.

use std::collections::BTreeSet;
use std::sync::Arc;

use fs_kernel_catalogs::registry::{Keyed, Registry};

use super::kind_of;
use crate::{Gate, KindHandler, Reason, Ruling, Subject};

/// `coming-soon`: no release at all, or a kind that is announced and has no handler yet.
pub struct ComingSoon {
    announced: Arc<BTreeSet<String>>,
    kinds: Arc<Registry<dyn KindHandler>>,
}

impl ComingSoon {
    /// With the announced kinds and the kinds that can be installed.
    #[must_use]
    pub fn new(announced: Arc<BTreeSet<String>>, kinds: Arc<Registry<dyn KindHandler>>) -> Self {
        Self { announced, kinds }
    }
}

impl Keyed for ComingSoon {
    fn key(&self) -> &'static str {
        "coming-soon"
    }
}

impl Gate for ComingSoon {
    fn ask(&self, subject: &Subject<'_>) -> Ruling {
        let kind = kind_of(subject.offer);
        let announced_kind = self.announced.contains(kind) && self.kinds.get(kind).is_none();
        if subject.offer.releases.is_empty() || announced_kind {
            Ruling::Refuse(Reason::new("coming-soon"))
        } else {
            Ruling::Pass
        }
    }
}
