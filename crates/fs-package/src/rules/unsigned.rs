//! Pattern: Strategy – refuses a file whose signature could never be checked.

use std::sync::Arc;

use fs_core_registry::Keyed;
use fs_core_value::CheckedName as _;

use crate::{Gate, Reason, Ruling, SignatureChecks, Subject};

/// `unsigned`: the file has no signature, one of the kind `none`, an empty address for it, or a kind no
/// signature operator ([`SignatureCheck`](crate::SignatureCheck)) exists for. It does not check the signature; that happens after the download.
pub struct Unsigned {
    checks: Arc<SignatureChecks>,
}

impl Unsigned {
    /// With the signature checks that exist.
    #[must_use]
    pub fn new(checks: Arc<SignatureChecks>) -> Self {
        Self { checks }
    }
}

impl Keyed for Unsigned {
    fn key(&self) -> &'static str {
        "unsigned"
    }
}

impl Gate for Unsigned {
    fn ask(&self, subject: &Subject<'_>) -> Ruling {
        // No file: that is the matter of another gate.
        let Some(candidate) = subject.candidate else {
            return Ruling::Pass;
        };
        let Some(signature) = candidate
            .file
            .signature
            .as_ref()
            .filter(|s| !s.is_none() && s.url.as_deref() != Some(""))
        else {
            return Ruling::Refuse(Reason::new("unsigned"));
        };
        if self.checks.get(signature.kind.as_str()).is_none() {
            return Ruling::CannotDecide(
                Reason::new("signature-kind-unknown").with(signature.kind.as_str()),
            );
        }
        Ruling::Pass
    }
}
