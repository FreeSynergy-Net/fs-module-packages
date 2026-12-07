//! Pattern: Value object (capability token) – the proof that every gate was asked and none said no.

use fs_kernel_catalogs::software::{Artifact, PackageName, Release};
use fs_kernel_signing::Digest;

/// One file of one package that passed the gates. Only [`Gates::judge`](crate::Gates::judge) makes one; the install
/// flow asks for this value, so "install without asking the gates" does not type-check. It is NOT `Verified`:
/// nothing was downloaded or measured yet (see the chain in the crate documentation).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Admitted {
    package: PackageName,
    version: Release,
    artifact: Artifact,
}

impl Admitted {
    pub(crate) fn new(package: PackageName, version: Release, artifact: Artifact) -> Self {
        Self {
            package,
            version,
            artifact,
        }
    }

    /// The package.
    #[must_use]
    pub fn package(&self) -> &PackageName {
        &self.package
    }

    /// The version.
    #[must_use]
    pub fn version(&self) -> &Release {
        &self.version
    }

    /// The chosen file as the catalog describes it: where it is, how big, which signature.
    #[must_use]
    pub fn artifact(&self) -> &Artifact {
        &self.artifact
    }

    /// The hash the file must have.
    #[must_use]
    pub fn digest(&self) -> &Digest {
        &self.artifact.digest
    }
}
