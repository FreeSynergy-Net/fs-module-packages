//! Pattern: State (typestate) – the third step: a [`Downloaded`] becomes a [`Checked`]. The proof comes from the
//! signature operator of the kind ([`SignatureCheck`](crate::SignatureCheck)); this step only chooses it and holds it to the bytes.

use std::io::{Read, Seek};
use std::sync::Arc;

use fs_core_os::Staged;
use fs_core_value::{CheckedName as _, Digest};

use crate::view::{Name, Release, SignatureView};
use crate::{Downloaded, Reason, SignatureTrust, Stop, Watch};

/// The checked bytes of an [`Admitted`], with their signer. Not copyable, used once by
/// [`Checked::confirm`](crate::Checked::confirm). The temporary file is already gone.
///
/// ```compile_fail
/// fn twice(c: fs_package::Checked<'_>) -> (fs_package::Checked<'_>, fs_package::Checked<'_>) {
///     (c.clone(), c)
/// }
/// ```
#[derive(Debug)]
#[must_use = "checked bytes that are not confirmed install nothing"]
pub struct Checked {
    pub(crate) package: Name,
    pub(crate) version: Release,
    pub(crate) digest: Digest,
    pub(crate) signature: Option<SignatureView>,
    pub(crate) staged: Arc<Staged>,
}

impl Downloaded<'_> {
    /// Reads the file ONCE, then [`SignatureTrust::stage`] measures THOSE bytes against the digest of the offer and asks the
    /// operator of the signature kind about exactly those bytes: they, and no later reading of the file, are what is staged. `trust.checks` is the registry
    /// the gates were built with.
    ///
    /// # Errors
    /// `unsigned`, `signature-kind-unknown`, `digest-mismatch`, `signature-missing`, `signature-invalid`,
    /// `signature-unknown-key`, `signature-purpose`, `signature-too-large`, `check-failed`, `cancelled`. The temporary file goes in every case.
    pub fn check(self, trust: &SignatureTrust<'_>, watch: &dyn Watch) -> Result<Checked, Stop> {
        let Self {
            admitted,
            mut file,
            signature,
        } = self;
        if watch.cancelled() {
            return Err(Reason::new("cancelled"));
        }
        let entry = admitted.file();
        let kind = entry
            .signature
            .as_ref()
            .filter(|s| !s.is_none())
            .ok_or_else(|| Reason::new("unsigned"))?
            .kind
            .as_str();
        let failed = |e: std::io::Error| Reason::new("check-failed").with(&e.to_string());
        let size = entry.size;
        let mut bytes = Vec::new();
        file.as_file_mut().rewind().map_err(failed)?;
        file.as_file_mut()
            .take(size.saturating_add(1))
            .read_to_end(&mut bytes)
            .map_err(failed)?;
        if bytes.len() as u64 != size {
            return Err(Reason::new("digest-mismatch"));
        }
        let staged = trust.stage(kind, bytes, signature, admitted.digest())?;
        Ok(Checked {
            staged: Arc::new(staged),
            package: admitted.package().clone(),
            version: admitted.version().clone(),
            digest: *admitted.digest(),
            signature: entry.signature.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    //! The gates refuse an unsigned file long before this step, so only a test inside the crate can bring one here.

    use fs_core_operators::{Operator, Outcome};
    use fs_core_value::KindKey;
    use fs_operator_signature_openpgp::{Fingerprint as Signer, SignatureClaim};
    use sha2::{Digest as _, Sha256};
    use tempfile::NamedTempFile;

    use super::*;
    use crate::view::{FileView, ReleaseView, Target};
    use crate::{Admitted, OfferView, ReleaseKeys, SignatureChecks};

    struct Go;

    impl Watch for Go {
        fn progress(&self, _: u64, _: u64) {}
        fn cancelled(&self) -> bool {
            false
        }
    }

    /// Registered under the name `none`: it must never be asked.
    struct Nothing;

    impl Operator for Nothing {
        type Input = SignatureClaim;
        type Yes = Signer;

        fn name(&self) -> &str {
            SignatureView::NONE
        }

        fn version(&self) -> u32 {
            1
        }

        fn decide(&self, _: &SignatureClaim) -> Outcome<Signer> {
            panic!("an operator was asked about an unsigned file")
        }
    }

    #[test]
    fn a_file_without_a_signature_is_unsigned_and_no_operator_is_asked() {
        let package = Name::new("net.example.tool").unwrap();
        let version = Release::new("1.0.0").unwrap();
        let none = SignatureView::new(KindKey::parse(SignatureView::NONE).unwrap(), None).unwrap();
        let mut checks = SignatureChecks::new();
        checks.register(Box::new(Nothing)).unwrap();
        let keys = ReleaseKeys::default();
        let trust = SignatureTrust {
            checks: &checks,
            keys: &keys,
            at: 0,
        };
        for signature in [Some(none), None] {
            let mut file = FileView::new(
                package.clone(),
                version.clone(),
                Target::parse("linux-gnu+x86_64+rpm").unwrap(),
                Digest::from_bytes(Sha256::digest(b"").into()),
                0,
            );
            file.signature = signature;
            let offer = OfferView::new(package.clone());
            let release = ReleaseView::new(version.clone());
            let downloaded = Downloaded {
                admitted: Admitted::new(&offer, &release, &file),
                file: NamedTempFile::new().unwrap(),
                signature: None,
            };
            let stop = downloaded.check(&trust, &Go).unwrap_err();
            assert_eq!(stop.code(), "unsigned");
        }
    }
}
