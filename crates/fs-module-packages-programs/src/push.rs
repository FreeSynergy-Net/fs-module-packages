//! The order of the calls around an install and a removal.
//!
//! Pattern: Process Manager (a tiny one: two steps, no state). A flow must never outlive its program, and a package must never be
//! half installed: so the workflow host hears of a package only AFTER the system install and the signature check succeeded, and a
//! package's flows are taken back BEFORE its files go.
use fs_module_packages_system::PackageName;

use crate::{ProgramsCall, PushRefusal, WorkflowHost};

/// The push of one package host to one workflow host.
pub struct Push<'a> {
    host: &'a dyn WorkflowHost,
}

impl<'a> Push<'a> {
    /// A push to `host`.
    #[must_use]
    pub fn to(host: &'a dyn WorkflowHost) -> Self {
        Self { host }
    }

    /// Call AFTER the system install and the signature check succeeded. A package that owns no program has nothing to push: pass
    /// `None` and no call is made.
    ///
    /// # Errors
    /// The host refused or could not be asked: the caller rolls the install back (nothing was written there on a refusal).
    pub fn after_install(&self, call: Option<&ProgramsCall>) -> Result<(), PushRefusal> {
        call.map_or(Ok(()), |call| self.host.install(call))
    }

    /// Call BEFORE the files of the package go. When it fails the caller stops with the package still installed: a flow must never
    /// outlive its program.
    ///
    /// # Errors
    /// The host refused or could not be asked.
    pub fn before_remove(&self, package: &PackageName) -> Result<(), PushRefusal> {
        self.host.uninstall(package)
    }
}
