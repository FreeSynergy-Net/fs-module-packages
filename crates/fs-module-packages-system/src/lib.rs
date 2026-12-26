//! Port of the package parts of fs-kernel-os 0.10.0 (frozen); one named one-wave facet: the trait and the elevation path live
//! HERE from now on, the old copy is not extended. Pattern: Strategy (`PackageSystem`) over a Capability (`RootRun`).
//!
//! * [`PackageSystem`] - one native package tool (`rpm`, `deb`, `msi`, `own-files`) as a strategy; [`Native`] runs the rules
//!   around it (ready, kept versions, switching), [`Together`] does several orders in one run.
//! * The package values: [`PackageName`], [`Version`], [`Order`], [`Origin`], [`PackageFiles`], [`Launch`], [`PackageWork`],
//!   [`Presence`].
//! * The elevation path: [`Privilege`] (asks the person every time), [`RootRun`] (the capability one elevated run is allowed
//!   with), [`ElevatedRun`] (a [`TrustedProgram`] of the system plus typed [`Argument`]s, never free text), [`Finished`].
//! * The one refusal type [`OsRefusal`].
//! * [`trust_system_tool`] - TEMPORARY, places-free: the one mint of a [`TrustedProgram`] of the system (the caller hands over the
//!   tools anchors and the closed elevatable list), until the OS crate of the new core has trusted paths.
//!
//! Type names and signatures are the ones of fs-kernel-os, so a consumer switches by changing a path only.

#![deny(missing_docs)]
#![warn(clippy::pedantic)]
// `OsRefusal` is the one refusal type of the contract (as in `fs-kernel-interfaces`).
#![allow(clippy::result_large_err)]

mod anchor;
mod elevated_argument;
mod install_plan;
#[cfg(feature = "kit")]
pub mod kit;
mod names;
mod os_refusal;
mod package_files;
mod package_ids;
mod package_launch;
mod package_native;
mod package_order;
mod package_origin;
mod package_system;
mod package_work;
mod place_refusal;
mod plain_name;
mod presence;
mod privilege;
mod prove;
mod run_output;
mod trusted;
pub mod windows_name;

pub use anchor::Anchor;
pub use elevated_argument::{Argument, PrivatePath};
pub use install_plan::{DetachedSignature, InstallPlan, SIGNATURE_MAX};
pub use names::PackageSystemName;
pub use os_refusal::{OsRefusal, OsRefusalKind};
pub use package_files::{InstallScope, MAX_FILES, PackageFiles};
pub use package_ids::{PackageName, PackageNameRefusal, Pre, Stage, Version};
pub use package_launch::Launch;
pub use package_native::Native;
pub use package_order::Order;
pub use package_origin::{Fingerprint, KeyId, Origin, RepoId, SignatureClaim};
pub use package_system::{Fact, PackageSystem, Prepared, Together};
pub use package_work::PackageWork;
pub use place_refusal::PlaceRefusal;
pub use plain_name::NAME_MAX;
pub use presence::{PACKAGE_STATE, Presence, SystemVersion};
pub use privilege::{ElevatedRun, ElevationEnd, ElevationStage, Ended, Privilege, RootRun};
pub use prove::trust_system_tool;
pub use run_output::{BUFFER_BYTES, Finished, MAX_BYTES, MAX_LINES, RunOutput, TailBuffer};
pub use trusted::{DeclaredBinary, FileIdentity, ProgramOrigin, TrustedProgram};
