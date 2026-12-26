//! The workflow host as the package host sees it.
//!
//! Pattern: Port (the transport, the stamp and the door permit profile are the adapter's, never this crate's).
use fs_module_packages_system::PackageName;

use crate::ProgramsCall;

/// Why the workflow host did not do what was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PushRefusal {
    /// The host answered no (a flow names a program that is not in the call, a program is owned by another package, ...). The one
    /// equal wire refusal; nothing was written there.
    Refused,
    /// The host could not be asked (not running, no answer in time): the state there is not known.
    Unreachable,
}

/// The two seat-only words of the workflow host for the package host.
pub trait WorkflowHost {
    /// `workflow.install {package, programs}`: all flows of the installed package, or nothing.
    ///
    /// # Errors
    /// [`PushRefusal`].
    fn install(&self, call: &ProgramsCall) -> Result<(), PushRefusal>;

    /// `workflow.uninstall {package}`: every shipped flow of the package and its index entries, in one write.
    ///
    /// # Errors
    /// [`PushRefusal`].
    fn uninstall(&self, package: &PackageName) -> Result<(), PushRefusal>;
}
