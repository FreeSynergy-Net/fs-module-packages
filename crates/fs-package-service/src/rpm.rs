//! Pattern: Adapter - `fs-os-rpm` as an [`OsObject`].

use std::path::Path;
use std::sync::Arc;

use fs_kernel_catalogs::software::TargetId;
use fs_kernel_interfaces::object::OsBackend;
use fs_kernel_registry::Keyed;
use fs_kernel_signing::Stage;
use fs_os_rpm::{Fingerprint, RepoId, Requirements, Rpm};

use crate::resolve::SET;
use crate::system::OsObject;

/// Our own channel: off while files of the module are installed, so no package of ours comes from anywhere but the
/// verified catalog. Data.
const CHANNEL: [&str; 1] = ["freesynergy"];

/// The signing key of our channel the rpm db must already trust before a run installs anything (the pinned fingerprint of
/// `/etc/pki/rpm-gpg/RPM-GPG-KEY-freesynergy`). A floor: no setting changes it, and a run never imports a key itself; the
/// installer's first start does that as one visible step of the person (INST-N3, decided by both advisors 21.12.2026).
const SIGNING_KEY: &str = "16A4A3EE563AEF51FCF0C55DED7B57C4A1904342";

/// The rpm system of this machine. Several files of one set go to `dnf` in one run, sealed against our channel.
#[derive(Debug)]
pub struct RpmSystem(Rpm);

impl RpmSystem {
    /// `folder` holds the private file handed to the package manager; `stage` is where checked bytes wait. The stage is
    /// not optional: the rpm object takes its file only from it (never from a path), so there is no rpm object without
    /// one. The module's stage drops a checked file when the run that holds it ends, claimed or not.
    ///
    /// # Panics
    /// Never in practice: the pinned key is a constant, and a unit test proves it is a fingerprint.
    #[must_use]
    pub fn new(folder: &Path, stage: Arc<dyn Stage>) -> Self {
        let off = CHANNEL.iter().filter_map(|id| RepoId::parse(id)).collect();
        let key = Fingerprint::parse(SIGNING_KEY).expect("the pinned key is 40 hex digits");
        Self(Rpm::sealed_trusting(folder, stage, off, key).collecting(SET))
    }
}

impl Keyed for RpmSystem {
    fn key(&self) -> &'static str {
        "rpm"
    }
}

/// What an rpm system takes, the closest first: this machine's arch, any arch, then a `noarch` package (`any+any`).
fn targets_of(arch: &str) -> Vec<TargetId> {
    [("linux-gnu", arch), ("linux-gnu", "any"), ("any", "any")]
        .iter()
        .filter_map(|(os, arch)| TargetId::parse(&format!("{os}+{arch}+rpm")))
        .collect()
}

impl OsObject for RpmSystem {
    fn backend(&self) -> &dyn OsBackend {
        &self.0
    }

    fn targets(&self) -> Vec<TargetId> {
        targets_of(std::env::consts::ARCH)
    }

    fn requirements(&self) -> Option<&dyn Requirements> {
        Some(&self.0)
    }

    fn channel_signer(&self) -> Option<fs_lib_package_command::Fingerprint> {
        fs_lib_package_command::Fingerprint::parse(SIGNING_KEY)
    }
}

#[cfg(test)]
mod tests {
    use super::{Fingerprint, SIGNING_KEY, TargetId, targets_of};

    #[test]
    fn the_pinned_signing_key_is_a_fingerprint() {
        assert!(Fingerprint::parse(SIGNING_KEY).is_some());
    }

    #[test]
    fn a_noarch_offer_is_a_candidate_after_the_closer_ones() {
        let all = targets_of("x86_64");
        let noarch = TargetId::parse("any+any+rpm").expect("a target");
        assert_eq!(all.len(), 3);
        assert_eq!(all.last(), Some(&noarch));
    }
}
