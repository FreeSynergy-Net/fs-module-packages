//! Pattern: Strategy – refuses a kind of package this module version does not know.

use std::sync::Arc;

use fs_kernel_catalogs::registry::Keyed;

use super::kind_of;
use crate::{Gate, Kinds, Reason, Ruling, Subject};

/// `not-supported`: the kind cannot be installed. Announced kinds are left to `coming-soon`.
pub struct NotSupported {
    kinds: Arc<Kinds>,
}

impl NotSupported {
    /// With the kinds of this module.
    #[must_use]
    pub fn new(kinds: Arc<Kinds>) -> Self {
        Self { kinds }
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
        if self.kinds.installable(kind) || self.kinds.only_announced(kind) {
            Ruling::Pass
        } else {
            Ruling::Refuse(Reason::new("not-supported").with(kind))
        }
    }
}
