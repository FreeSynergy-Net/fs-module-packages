//! Pattern: Adapter - `fs-os-rpm` as an [`OsObject`].

use std::path::Path;
use std::sync::Arc;

use fs_interfaces::object::OsBackend;
use fs_kernel_catalogs::software::{PackageName, TargetId};
use fs_kernel_registry::Keyed;
use fs_kernel_signing::Stage;
use fs_os_rpm::Rpm;

use crate::system::{OsObject, Presence};

/// The rpm system of this machine. It takes no transactions (TX-4, TX-7 come first).
#[derive(Debug)]
pub struct RpmSystem(Rpm);

impl RpmSystem {
    /// `folder` holds the private file handed to the package manager; `stage` is where checked bytes wait.
    #[must_use]
    pub fn new(folder: &Path, stage: Arc<dyn Stage>) -> Self {
        Self(Rpm::new(folder, stage))
    }
}

impl Keyed for RpmSystem {
    fn key(&self) -> &'static str {
        "rpm"
    }
}

impl OsObject for RpmSystem {
    fn backend(&self) -> &dyn OsBackend {
        &self.0
    }

    fn targets(&self) -> Vec<TargetId> {
        [std::env::consts::ARCH, "any"]
            .iter()
            .filter_map(|arch| TargetId::parse(&format!("linux-gnu+{arch}+rpm")))
            .collect()
    }

    /// `fs-os-rpm` says only a version or nothing, and "nothing" also means "rpm failed" or "a version it cannot
    /// name": so never [`Presence::Absent`]. Until the contract's `package.state` is served, nothing is installed
    /// for the first time.
    fn presence(&self, name: &PackageName) -> Presence {
        self.0
            .installed_version(name)
            .map_or(Presence::Unknown, |v| Presence::Present(v.into()))
    }
}
