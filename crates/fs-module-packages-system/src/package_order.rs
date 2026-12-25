//! Pattern: Value Object - an install or update that passed the door: the proof is for the hash the command named and the bytes
//! were measured against it ([`Staged`] exists only so). Moved from `fs-lib-package-command` (`Order`).

use fs_kernel_signing::Staged;

use crate::{PackageName, Version};

/// What a package system is asked to switch to: the package, the version the command names, the measured bytes with their proof
/// and where the file came from.
#[derive(Debug)]
pub struct Order<'a> {
    name: &'a PackageName,
    version: Version,
    staged: &'a Staged,
    source: &'a str,
}

impl<'a> Order<'a> {
    /// The order for `name` at `version`; `source` is empty when the command does not say (bounded, no control characters: the
    /// door that builds the order has cut it).
    #[must_use]
    pub fn new(
        name: &'a PackageName,
        version: Version,
        staged: &'a Staged,
        source: &'a str,
    ) -> Self {
        Self {
            name,
            version,
            staged,
            source,
        }
    }

    /// The package.
    #[must_use]
    pub fn name(&self) -> &'a PackageName {
        self.name
    }

    /// The version the command names.
    #[must_use]
    pub fn version(&self) -> Version {
        self.version
    }

    /// The measured bytes with their proof. Its withdrawal is the cancel.
    #[must_use]
    pub fn staged(&self) -> &'a Staged {
        self.staged
    }

    /// Where the file came from; empty when the command does not say.
    #[must_use]
    pub fn source(&self) -> &'a str {
        self.source
    }
}
