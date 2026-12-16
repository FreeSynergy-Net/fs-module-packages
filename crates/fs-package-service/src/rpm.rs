//! Pattern: Adapter - `fs-os-rpm` as an [`OsObject`].

use std::path::Path;
use std::sync::Arc;

use fs_interfaces::object::OsBackend;
use fs_kernel_catalogs::software::TargetId;
use fs_kernel_registry::Keyed;
use fs_kernel_signing::Stage;
use fs_os_rpm::{RepoId, Requirements, Rpm};

use crate::resolve::SET;
use crate::system::OsObject;

/// Our own channel: off while files of the module are installed, so no package of ours comes from anywhere but the
/// verified catalog. Data.
const CHANNEL: [&str; 1] = ["freesynergy"];

/// The rpm system of this machine. Several files of one set go to `dnf` in one run, sealed against our channel.
#[derive(Debug)]
pub struct RpmSystem(Rpm);

impl RpmSystem {
    /// `folder` holds the private file handed to the package manager; `stage` is where checked bytes wait.
    #[must_use]
    pub fn new(folder: &Path, stage: Arc<dyn Stage>) -> Self {
        let off = CHANNEL.iter().filter_map(|id| RepoId::parse(id)).collect();
        Self(Rpm::sealed(folder, stage, off).collecting(SET))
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
}

#[cfg(test)]
mod tests {
    use super::{TargetId, targets_of};

    #[test]
    fn a_noarch_offer_is_a_candidate_after_the_closer_ones() {
        let all = targets_of("x86_64");
        let noarch = TargetId::parse("any+any+rpm").expect("a target");
        assert_eq!(all.len(), 3);
        assert_eq!(all.last(), Some(&noarch));
    }
}
