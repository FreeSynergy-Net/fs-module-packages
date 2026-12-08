//! Pattern: Strategy in a Registry - one object per way this system keeps software; the host picks the ones that fit.

use std::sync::Arc;

use fs_interfaces::module::Value;
use fs_interfaces::object::{Host, OsBackend};
use fs_kernel_catalogs::software::{PackageName, Release, TargetId};
use fs_kernel_registry::Keyed;

/// Pattern: Value Object - what the system has under a package name. "Could not find out" is never "not there".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Presence {
    /// Surely nothing: only this allows a first install.
    Absent,
    /// Installed in exactly this version.
    Present(Release),
    /// Not found out.
    Unknown,
}

/// Pattern: Adapter - what the module asks of ONE OS object: its command door, the files it takes and what the system
/// has. [`Keyed::key`] is the key of the backend. Blocking.
pub trait OsObject: Keyed + Send + Sync {
    /// The command door of the contract.
    fn backend(&self) -> &dyn OsBackend;

    /// The targets this object installs, best first.
    fn targets(&self) -> Vec<TargetId>;

    /// What the system has under the name now.
    fn presence(&self, name: &PackageName) -> Presence;
}

/// The objects of `all` whose backend works on `host`.
#[must_use]
pub fn fitting(all: Vec<Arc<dyn OsObject>>, host: &Host) -> Vec<Arc<dyn OsObject>> {
    all.into_iter().filter(|o| o.backend().fits(host)).collect()
}

/// This machine. Without a readable os-release there are no facts, and no object that asks for them fits.
#[must_use]
pub fn this_host() -> Host {
    let facts = os_release::OsRelease::new().map_or_else(
        |_| Vec::new(),
        |system| {
            vec![
                Value::new("os-release.id", &system.id),
                Value::new("os-release.id-like", &system.id_like),
            ]
        },
    );
    let system = if cfg!(target_os = "linux") {
        "unknown-linux-gnu"
    } else {
        std::env::consts::OS
    };
    Host::new(&format!("{}-{system}", std::env::consts::ARCH), facts)
}
