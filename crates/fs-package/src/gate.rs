//! Pattern: Strategy – the trait of one refusal rule and the values it is asked about.

use fs_kernel_registry::Keyed;

use crate::view::{FileView, Release, ReleaseView, Target, Version};
use crate::{Floor, OfferView, Ruling};

/// Pattern: Strategy – one reason why an offer (or one file of it) is not installed here.
///
/// A gate does NO input or output (no file, network, process or clock) and changes nothing: it reads the subject and
/// what it was built with, and the same question gets the same ruling. [`Keyed::key`] is its name in the registry.
pub trait Gate: Keyed + Send + Sync {
    /// The ruling about this subject.
    fn ask(&self, subject: &Subject<'_>) -> Ruling;
}

/// What a gate is asked about.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct Subject<'a> {
    /// The offer of the catalog.
    pub offer: &'a OfferView,
    /// This machine.
    pub machine: &'a Machine,
    /// The file in question; `None` when the offer has no file for any target of this machine.
    pub candidate: Option<Candidate<'a>>,
}

impl<'a> Subject<'a> {
    /// A subject. Only [`Gates::judge`](crate::Gates::judge) chooses candidates for a decision; this is for asking
    /// a single gate (its tests).
    #[must_use]
    pub fn new(
        offer: &'a OfferView,
        machine: &'a Machine,
        candidate: Option<Candidate<'a>>,
    ) -> Self {
        Self {
            offer,
            machine,
            candidate,
        }
    }
}

/// One file of one release.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct Candidate<'a> {
    /// The release.
    pub release: &'a ReleaseView,
    /// The file.
    pub file: &'a FileView,
}

impl<'a> Candidate<'a> {
    /// A file with its release.
    #[must_use]
    pub fn new(release: &'a ReleaseView, file: &'a FileView) -> Self {
        Self { release, file }
    }
}

/// What this machine and this module can do.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Machine {
    /// The version `fs:min-store` is compared with: the version of this module package.
    pub store: Release,
    /// The targets this machine takes, best first (from the OS objects that fit the host). A package without machine
    /// code has the architecture `any`: whoever builds this list names those targets too.
    pub targets: Vec<Target>,
    /// What an update must be above; `None` for a first install.
    pub floor: Option<Floor>,
}

impl Machine {
    /// This module on a machine with these targets.
    #[must_use]
    pub fn new(targets: Vec<Target>) -> Self {
        // A crate version outside our scheme counts as 0.0.0: every `fs:min-store` then refuses.
        let own = Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or(Version::new(0, 0, 0));
        Self {
            store: own.into(),
            targets,
            floor: None,
        }
    }

    /// The same machine for an update of what it has.
    #[must_use]
    pub fn above(mut self, floor: Floor) -> Self {
        self.floor = Some(floor);
        self
    }

    /// The same machine with another module version (a module that is about to replace this one).
    #[must_use]
    pub fn with_store(mut self, store: Release) -> Self {
        self.store = store;
        self
    }
}
