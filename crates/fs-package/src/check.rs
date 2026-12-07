//! Pattern: State (typestate) – the third step: a [`Downloaded`] becomes a [`Checked`]. The proof comes from the
//! [`Verifier`] object of the signature kind; this step only chooses it and holds it to the bytes.

use std::io::{Read, Seek};
use std::sync::Arc;

use fs_kernel_catalogs::registry::Registry;
use fs_kernel_signing::{Digest, Staged, Verifier, VerifyError, VerifyRequest};

use crate::{Admitted, Downloaded, Reason, Stop, Watch};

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
pub struct Checked<'o> {
    pub(crate) admitted: Admitted<'o>,
    pub(crate) staged: Arc<Staged>,
}

impl<'o> Downloaded<'o> {
    /// Asks the verifier of the signature kind about the file, then reads the file ONCE and measures THOSE bytes:
    /// they, and no later reading of the file, are what is staged. `verifiers` is the registry the gates were built
    /// with.
    ///
    /// # Errors
    /// `unsigned`, `signature-kind-unknown`, `digest-mismatch`, `signature-missing`, `signature-invalid`,
    /// `signature-unknown-key`, `check-failed`, `cancelled`. The temporary file goes in every case.
    pub fn check(
        self,
        verifiers: &Registry<dyn Verifier>,
        watch: &dyn Watch,
    ) -> Result<Checked<'o>, Stop> {
        let Self {
            admitted,
            mut file,
            signature,
        } = self;
        if watch.cancelled() {
            return Err(Reason::new("cancelled"));
        }
        let artifact = admitted.artifact();
        let kind = artifact
            .signature
            .as_ref()
            .filter(|s| !s.kind.is_none())
            .ok_or_else(|| Reason::new("unsigned"))?
            .kind
            .as_str();
        let object = verifiers
            .get(kind)
            .ok_or_else(|| Reason::new("signature-kind-unknown").with(kind))?;
        let mut request = VerifyRequest::new(file.path(), admitted.digest());
        if let Some(signature) = &signature {
            request = request.with_signature(signature);
        }
        let verified = object.verify(&request).map_err(refused)?;
        // A proof about other bytes, or from another kind than the catalog names, is no proof here.
        if verified.digest() != admitted.digest() || verified.kind() != kind {
            return Err(Reason::new("check-failed").with("the proof is about something else"));
        }

        let failed = |e: std::io::Error| Reason::new("check-failed").with(&e.to_string());
        let size = artifact.size;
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
            staged: Arc::new(Staged::new(verified, bytes)),
            admitted,
        })
    }
}

/// The text key of a verifier's "no".
fn refused(error: VerifyError) -> Reason {
    match error {
        VerifyError::DigestMismatch => Reason::new("digest-mismatch"),
        VerifyError::Missing => Reason::new("signature-missing"),
        VerifyError::Invalid => Reason::new("signature-invalid"),
        VerifyError::UnknownKey(key) => Reason::new("signature-unknown-key").with(&key),
        VerifyError::Failed(why) => Reason::new("check-failed").with(&why),
        // A case this version does not know is still a "no".
        _ => Reason::new("check-failed"),
    }
}
