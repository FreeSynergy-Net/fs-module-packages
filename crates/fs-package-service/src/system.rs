//! Pattern: Strategy in a Registry - one object per way this system keeps software; the host picks the ones that fit.

use std::sync::Arc;

use fs_kernel_catalogs::software::TargetId;
use fs_kernel_interfaces::module::Value;
use fs_kernel_interfaces::object::{Host, OsBackend};
use fs_kernel_registry::Keyed;
use fs_os_rpm::Requirements;

/// Pattern: Adapter - what the module asks of ONE OS object: its command door (which also says what the system has,
/// `package.state`) and the files it takes. [`Keyed::key`] is the key of the backend. Blocking.
pub trait OsObject: Keyed + Send + Sync {
    /// The command door of the contract.
    fn backend(&self) -> &dyn OsBackend;

    /// The targets this object installs, best first.
    fn targets(&self) -> Vec<TargetId>;

    /// What a checked file needs of this system and what the system has, asked as the person. `None`: this system
    /// cannot be asked, and its own package manager is the only judge.
    fn requirements(&self) -> Option<&dyn Requirements> {
        None
    }

    /// The key this object's channel is signed with: an installed file whose signature names it came from our channel.
    /// `None` (the default): nothing is proven, so no package without a record is ever updated here (fail closed).
    fn channel_signer(&self) -> Option<fs_lib_package_command::Fingerprint> {
        None
    }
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
