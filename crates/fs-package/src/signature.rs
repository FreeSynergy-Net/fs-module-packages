//! Pattern: Registry of operators – the signature checks that exist, one operator per signature kind, and what one check is asked
//! with: the release keys the caller trusts and the time the caller names (no clock in here and none in an operator).

use fs_core_operators::Operator;
use fs_core_registry::{Keyed, Registry};
use fs_operator_signature_openpgp::{Fingerprint, SignatureClaim};

/// A signature check: a claim of data, signature, keys, time and purpose in, the fingerprint of the signer or a coded no out. Every
/// [`Operator`] of that shape is one; its kind name (`openpgp-detached`) is its key in [`SignatureChecks`].
pub trait SignatureCheck:
    Operator<Input = SignatureClaim, Yes = Fingerprint> + Send + Sync
{
}

impl<T> SignatureCheck for T where
    T: Operator<Input = SignatureClaim, Yes = Fingerprint> + Send + Sync
{
}

impl Keyed for dyn SignatureCheck {
    fn key(&self) -> &str {
        self.name()
    }
}

/// The signature checks that exist, keyed by the signature kind.
pub type SignatureChecks = Registry<dyn SignatureCheck>;

/// The release keys the caller trusts: armored public keys, nothing built in. An empty set trusts nobody.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReleaseKeys(Vec<String>);

impl ReleaseKeys {
    /// These armored public keys.
    #[must_use]
    pub fn new(keys: Vec<String>) -> Self {
        Self(keys)
    }

    /// The armored keys.
    #[must_use]
    pub fn armored(&self) -> &[String] {
        &self.0
    }
}

/// What one check after a download is asked with: the checks, the trusted keys and the time of the check in unix seconds.
#[derive(Debug, Clone, Copy)]
pub struct SignatureTrust<'a> {
    /// The checks that exist (the same registry the gates were built with).
    pub checks: &'a SignatureChecks,
    /// The keys whose signature counts.
    pub keys: &'a ReleaseKeys,
    /// The time of the check, unix seconds, from the caller's clock.
    pub at: u64,
}
