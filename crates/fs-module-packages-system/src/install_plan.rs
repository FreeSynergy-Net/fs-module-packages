//! The plan of ONE install: what the package service writes and the install helper reads, once.
//!
//! Pattern: Value Object (parse, don't validate) - a record of typed values and nothing else: the package, its version, the package
//! system, the digest and the private place of the staged file, and the detached signature with its kind. There is NO argument list and
//! NO free text: the helper builds the arguments itself from the reviewed flags of the kind, so a plan written by a service (possibly
//! driven by an AI) cannot add a flag. The signature travels with the plan because the helper verifies the file where it uses it
//! (it cannot receive a `Staged` from another process). This module does no I/O; how the record is written to and read from a private
//! file is a card (one record, written once, read once, no free text).

use fs_kernel_signing::{Digest, SignatureKind};

use fs_kernel_types::CheckedName as _;

use crate::{OsRefusal, PackageName, PackageSystemName, PrivatePath, Version};

/// The longest detached signature in bytes (the limit of the download of a signature).
pub const SIGNATURE_MAX: usize = 64 * 1024;

/// Pattern: Value Object - the bytes of a detached signature: at least one byte and at most [`SIGNATURE_MAX`]. Bytes, no text.
#[derive(Clone, PartialEq, Eq)]
pub struct DetachedSignature(Vec<u8>);

impl DetachedSignature {
    /// The signature `bytes`.
    ///
    /// # Errors
    /// `Forbidden`: no bytes, or more than [`SIGNATURE_MAX`].
    pub fn new(bytes: Vec<u8>) -> Result<Self, OsRefusal> {
        if bytes.is_empty() || bytes.len() > SIGNATURE_MAX {
            return Err(OsRefusal::forbidden(
                "a detached signature has between one byte and 64 KiB",
            ));
        }
        Ok(Self(bytes))
    }

    /// The bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

/// A signature is long and meaningless to read: only its length shows.
impl std::fmt::Debug for DetachedSignature {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "DetachedSignature({} bytes)", self.0.len())
    }
}

/// Pattern: Value Object - the plan of one install. Made only by [`InstallPlan::new`]; no argument list, no free text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallPlan {
    package: PackageName,
    version: Version,
    system: PackageSystemName,
    digest: Digest,
    staged: PrivatePath,
    signature: DetachedSignature,
    signature_kind: SignatureKind,
}

impl InstallPlan {
    /// The plan to install `package` `version` with the package system `system`, from the file `staged` (its sha256 `digest`),
    /// signed by `signature` of the kind `signature_kind`.
    ///
    /// # Errors
    /// `Forbidden`: the package system is not `rpm` (`deb` is refused until a root-side signature check exists: `dpkg -i` verifies nothing), or the signature kind is "none" (an unsigned package has no plan: "no signature" is not a kind of signature).
    pub fn new(
        package: PackageName,
        version: Version,
        system: PackageSystemName,
        digest: Digest,
        staged: PrivatePath,
        signature: DetachedSignature,
        signature_kind: SignatureKind,
    ) -> Result<Self, OsRefusal> {
        // only rpm takes the root path: rpm itself verifies the file it opens at root (signature and digests), which is the guard
        // against a swap after the helper's own early check. deb, own-files and every other system are refused here, before any
        // helper is started (`dpkg -i` verifies no signature at root)
        if system.as_str() != "rpm" {
            return Err(OsRefusal::forbidden(
                "only rpm takes the root path of the install helper",
            ));
        }
        if signature_kind.is_none() {
            return Err(OsRefusal::forbidden(
                "an unsigned package has no install plan",
            ));
        }
        Ok(Self {
            package,
            version,
            system,
            digest,
            staged,
            signature,
            signature_kind,
        })
    }

    /// The package.
    #[must_use]
    pub fn package(&self) -> &PackageName {
        &self.package
    }

    /// Its version.
    #[must_use]
    pub fn version(&self) -> &Version {
        &self.version
    }

    /// The package system that installs it.
    #[must_use]
    pub fn system(&self) -> &PackageSystemName {
        &self.system
    }

    /// The sha256 the staged file must have.
    #[must_use]
    pub fn digest(&self) -> &Digest {
        &self.digest
    }

    /// The staged file inside the private place.
    #[must_use]
    pub fn staged(&self) -> &PrivatePath {
        &self.staged
    }

    /// The detached signature of the file.
    #[must_use]
    pub fn signature(&self) -> &DetachedSignature {
        &self.signature
    }

    /// The kind of that signature (it picks the verifier).
    #[must_use]
    pub fn signature_kind(&self) -> &SignatureKind {
        &self.signature_kind
    }
}
