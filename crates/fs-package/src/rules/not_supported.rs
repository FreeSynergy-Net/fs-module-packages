//! Pattern: Strategy – refuses a kind of package this module version does not know.

use std::collections::BTreeSet;
use std::sync::Arc;

use fs_kernel_catalogs::registry::{Keyed, Registry};

use super::kind_of;
use crate::{Gate, KindHandler, Reason, Ruling, Subject};

/// `not-supported`: no handler for the kind. Announced kinds are left to `coming-soon`.
pub struct NotSupported {
    announced: Arc<BTreeSet<String>>,
    kinds: Arc<Registry<dyn KindHandler>>,
}

impl NotSupported {
    /// With the announced kinds and the kinds that can be installed.
    #[must_use]
    pub fn new(announced: Arc<BTreeSet<String>>, kinds: Arc<Registry<dyn KindHandler>>) -> Self {
        Self { announced, kinds }
    }
}

impl Keyed for NotSupported {
    fn key(&self) -> &'static str {
        "not-supported"
    }
}

impl Gate for NotSupported {
    fn ask(&self, subject: &Subject<'_>) -> Ruling {
        let kind = kind_of(subject.offer);
        if self.kinds.get(kind).is_some() || self.announced.contains(kind) {
            Ruling::Pass
        } else {
            Ruling::Refuse(Reason::new("not-supported").with(kind))
        }
    }
}
