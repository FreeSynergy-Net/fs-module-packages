//! Pattern: State (typestate) – the third step: a [`Downloaded`] becomes a [`Checked`]. The proof comes from the
//! [`Verifier`] object of the signature kind; this step only chooses it and holds it to the bytes.

use std::io::{Read, Seek};
use std::sync::Arc;

use fs_kernel_registry::Registry;
use fs_kernel_signing::{
    CheckedName, Digest, Purpose, Staged, Verifier, VerifyError, VerifyRequest,
};

use crate::view::{Name, Release, SignatureView};
use crate::{Downloaded, Reason, Stop, Watch};

/// The standard purpose a signature of a package file must name (data of the contract, `purposes.txt`).
const PURPOSE: &str = "package";

/// The checked bytes of an [`Admitted`], with their proof. Not copyable, used once by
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
    /// Asks the verifier of the signature kind about the file, then reads the file ONCE and measures THOSE bytes:
    /// they, and no later reading of the file, are what is staged. `verifiers` is the registry the gates were built
    /// with.
    ///
    /// # Errors
    /// `unsigned`, `signature-kind-unknown`, `digest-mismatch`, `signature-missing`, `signature-invalid`,
    /// `signature-unknown-key`, `signature-purpose`, `check-failed`, `cancelled`. The temporary file goes in every case.
    pub fn check(
        self,
        verifiers: &Registry<dyn Verifier>,
        watch: &dyn Watch,
    ) -> Result<Checked, Stop> {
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
            .filter(|s| !s.kind.is_none())
            .ok_or_else(|| Reason::new("unsigned"))?
            .kind
            .as_str();
        let object = verifiers
            .get(kind)
            .ok_or_else(|| Reason::new("signature-kind-unknown").with(kind))?;
        let purpose = Purpose::parse(PURPOSE)
            .map_err(|_| Reason::new("check-failed").with("no purpose of a package"))?;
        let mut request = VerifyRequest::new(file.path(), admitted.digest(), &purpose);
        if let Some(signature) = &signature {
            request = request.with_signature(signature);
        }
        let verified = object.verify(&request).map_err(refused)?;
        // A proof about other bytes, or from another kind than the catalog names, is no proof here.
        if verified.digest() != admitted.digest() || verified.kind() != kind {
            return Err(Reason::new("check-failed").with("the proof is about something else"));
        }

        let failed = |e: std::io::Error| Reason::new("check-failed").with(&e.to_string());
        let size = entry.size;
        let mut bytes = Vec::new();
        file.as_file_mut().rewind().map_err(failed)?;
        file.as_file_mut()
            .take(size.saturating_add(1))
            .read_to_end(&mut bytes)
            .map_err(failed)?;
        if bytes.len() as u64 != size || Digest::of(&bytes) != *verified.digest() {
            return Err(Reason::new("digest-mismatch"));
        }
        Ok(Checked {
            // the bytes were measured above; the contract measures them again
            staged: Arc::new(
                Staged::new(verified, bytes).map_err(|_| Reason::new("digest-mismatch"))?,
            ),
            package: admitted.package().clone(),
            version: admitted.version().clone(),
            digest: admitted.digest().clone(),
            signature: entry.signature.clone(),
        })
    }
}

/// The text key of a verifier's "no".
fn refused(error: VerifyError) -> Reason {
    match error {
        VerifyError::DigestMismatch => Reason::new("digest-mismatch"),
        VerifyError::Missing => Reason::new("signature-missing"),
        VerifyError::Invalid => Reason::new("signature-invalid"),
        VerifyError::UnknownKey(key) => Reason::new("signature-unknown-key").with(key.as_str()),
        VerifyError::Expired => {
            Reason::new("check-failed").with("signature refused: SignatureExpired")
        }
        // no purpose (signed before purposes existed), another one, or several: none of them is a package signature
        VerifyError::WrongPurpose { .. } | VerifyError::SeveralPurposes { .. } => {
            Reason::new("signature-purpose")
        }
        VerifyError::Failed(why) => Reason::new("check-failed").with(&why),
        // A case this version does not know is still a "no".
        _ => Reason::new("check-failed"),
    }
}

#[cfg(test)]
mod tests {
    //! The gates refuse an unsigned file long before this step, so only a test inside the crate can bring one here.

    use fs_kernel_registry::Keyed;
    use fs_kernel_signing::{SignatureKind, Verified};
    use tempfile::NamedTempFile;

    use super::*;
    use crate::view::{FileView, ReleaseView, Target};
    use crate::{Admitted, OfferView};

    struct Go;

    impl Watch for Go {
        fn progress(&self, _: u64, _: u64) {}
        fn cancelled(&self) -> bool {
            false
        }
    }

    /// Registered under the name `none`: it must never be asked.
    struct Nothing;

    impl Keyed for Nothing {
        fn key(&self) -> &'static str {
            SignatureKind::NONE
        }
    }

    impl Verifier for Nothing {
        fn verify(&self, _: &VerifyRequest<'_>) -> Result<Verified, VerifyError> {
            panic!("a verifier was asked about an unsigned file")
        }
    }

    #[test]
    fn a_file_without_a_signature_is_unsigned_and_no_verifier_is_asked() {
        let package = Name::new("net.example.tool").unwrap();
        let version = Release::new("1.0.0").unwrap();
        let none =
            SignatureView::new(SignatureKind::new(SignatureKind::NONE).unwrap(), None).unwrap();
        let mut verifiers: Registry<dyn Verifier> = Registry::new();
        verifiers.register(Box::new(Nothing)).unwrap();
        for signature in [Some(none), None] {
            let mut file = FileView::new(
                package.clone(),
                version.clone(),
                Target::parse("linux-gnu+x86_64+rpm").unwrap(),
                Digest::of(b""),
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
            let stop = downloaded.check(&verifiers, &Go).unwrap_err();
            assert_eq!(stop.code(), "unsigned");
        }
    }
}
