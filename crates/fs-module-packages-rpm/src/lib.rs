//! The package kind `rpm`. Pattern: Strategy ([`Rpm`] is a kind of `fs_module_packages_system::PackageSystem`, name `rpm`).
//!
//! One responsibility: the format. Ask `rpm` what is installed, what a file holds, which package a path belongs to and where a package
//! came from, hand the file to `dnf`, remove a package again. The person confirms root themselves; we never see a password. A run
//! starts only while the rpm db already trusts the pinned key, and never imports one. The rules around a package system (the file is
//! what was asked, it must have arrived, put back what was switched) are `Native` of the system crate; starting a program and the
//! private file are `fs-lib-system-program`. No catalog, no signature decision, no commands on the PATH, no menu entries.
//! Written with AI help (Claude Sonnet 5.5).
#![deny(missing_docs)]
#![warn(clippy::pedantic)]
// `OsRefusal` is the one refusal type of the contract (as in the system crate).
#![allow(clippy::result_large_err)]

mod answers;
mod capability;
mod flags;
mod launchable;
mod origin;
mod repos;
mod requires;
mod rpm;
mod system;
mod tool;
mod waiting;

pub use capability::{Capability, Expression, Provision, Relation, RequiredVersion, Requirement};
pub use requires::Requirements;
pub use rpm::Rpm;

#[cfg(all(test, unix))]
mod test_kit;
#[cfg(all(test, unix))]
mod tests;
#[cfg(all(test, unix))]
mod tests_key;
#[cfg(all(test, unix))]
mod tests_launchable;
#[cfg(all(test, unix))]
mod tests_origin;
#[cfg(all(test, unix))]
mod tests_repos;
#[cfg(all(test, unix))]
mod tests_requires;
#[cfg(all(test, unix))]
mod tests_security;
#[cfg(all(test, unix))]
mod tests_state;
#[cfg(all(test, unix))]
mod tests_tool;
