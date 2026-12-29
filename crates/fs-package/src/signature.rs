//! Pattern: Registry of operators – the signature checks that exist, one operator per signature kind, and what one check is asked
//! with: the release keys the caller trusts and the time the caller names (no clock in here and none in an operator).

use fs_core_operators::{Operator, Outcome, Refusal};
use fs_core_os::Staged;
use fs_core_registry::{Keyed, Registry};
use fs_core_value::Digest;
use fs_operator_signature_openpgp::{Fingerprint, SignatureClaim};
use sha2::{Digest as _, Sha256};

use crate::Reason;

/// The standard purpose a signature of a package file must name (data of the contract, `purposes.txt`).
pub const PURPOSE: &str = "package";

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

impl SignatureTrust<'_> {
    /// Measures `bytes` against `expected` (the digest of the offer), then asks the operator of `kind` about exactly those bytes with
    /// the detached `signature`, the trusted keys, the time and the purpose of a package; a yes stages them with the signer.
    ///
    /// # Errors
    /// `signature-kind-unknown`, `digest-mismatch`, `signature-missing`, `signature-invalid`, `signature-unknown-key`,
    /// `signature-purpose`, `signature-too-large`, `check-failed` (another no, an answer of another kind, nothing, not yet, or no fingerprint of a key).
    pub fn stage(
        &self,
        kind: &str,
        bytes: Vec<u8>,
        signature: Option<Vec<u8>>,
        expected: &Digest,
    ) -> Result<Staged, Reason> {
        let operator = self
            .checks
            .get(kind)
            .ok_or_else(|| Reason::new("signature-kind-unknown").with(kind))?;
        if Digest::from_bytes(Sha256::digest(&bytes).into()) != *expected {
            return Err(Reason::new("digest-mismatch"));
        }
        let claim = SignatureClaim {
            data: bytes,
            signature,
            keys: self.keys.armored().to_vec(),
            at: self.at,
            purpose: Some(PURPOSE.to_owned()),
        };
        let failed = |why: &str| Reason::new("check-failed").with(why);
        let signer = match operator.decide(&claim) {
            Outcome::Yes(fingerprint) => {
                fs_core_os::Fingerprint::parse(&fingerprint.0.to_ascii_lowercase())
                    .ok_or_else(|| failed("no fingerprint of a key"))?
            }
            // A no from another kind than the catalog names is no answer here.
            Outcome::No(refusal) if refusal.by == kind => return Err(refused(&refusal)),
            Outcome::No(_) => return Err(failed("the answer is about something else")),
            Outcome::Nothing => return Err(failed("no answer")),
            Outcome::NotYet(missing) => return Err(failed(&missing.code)),
        };
        Staged::new(claim.data, expected.as_bytes(), signer)
            .map_err(|_| Reason::new("digest-mismatch"))
    }
}

/// The text key of an operator's "no" (the codes of the `OpenPGP` kind; another code is a `check-failed` with that code).
fn refused(refusal: &Refusal) -> Reason {
    match refusal.code.as_str() {
        "signature-missing" => Reason::new("signature-missing"),
        "signature-invalid" => Reason::new("signature-invalid"),
        "key-unknown" => Reason::new("signature-unknown-key"),
        // no purpose (signed before purposes existed), another one, or several: none of them is a package signature
        "purpose-mismatch" => Reason::new("signature-purpose"),
        // the file, the signature or the keys are over the bounds of the operator: it read nothing of them
        "claim-too-large" => Reason::new("signature-too-large"),
        code => Reason::new("check-failed").with(&format!("signature refused: {code}")),
    }
}
