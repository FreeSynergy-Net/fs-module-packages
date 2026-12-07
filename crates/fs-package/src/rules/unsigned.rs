//! Pattern: Strategy – refuses a file whose signature could never be checked.

use std::sync::Arc;

use fs_kernel_catalogs::registry::{Keyed, Registry};
use fs_kernel_signing::Verifier;

use crate::{Gate, Reason, Ruling, Subject};

/// `unsigned`: the file has no signature, one of the kind `none`, an empty address for it, or a kind no
/// [`Verifier`] exists for. It does not check the signature; that happens after the download.
pub struct Unsigned {
    verifiers: Arc<Registry<dyn Verifier>>,
}

impl Unsigned {
    /// With the signature checks that exist.
    #[must_use]
    pub fn new(verifiers: Arc<Registry<dyn Verifier>>) -> Self {
        Self { verifiers }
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
            .artifact
            .signature
            .as_ref()
            .filter(|s| !s.kind.is_none() && s.url.as_deref() != Some(""))
        else {
            return Ruling::Refuse(Reason::new("unsigned"));
        };
        if self.verifiers.get(signature.kind.as_str()).is_none() {
            return Ruling::CannotDecide(
                Reason::new("signature-kind-unknown").with(signature.kind.as_str()),
            );
        }
        Ruling::Pass
    }
}
