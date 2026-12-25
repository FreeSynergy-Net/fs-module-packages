//! The package kind `deb`. Pattern: Strategy ([`Deb`] is a kind of `fs_module_packages_system::PackageSystem`, name `deb`).
//!
//! One responsibility: the format. Ask `dpkg` what is installed, what a file holds and which package a path belongs to, hand
//! the file to `apt-get`, remove a package again. The person confirms root themselves; we never see a password. The rules around a
//! package system (the file is what was asked, it must have arrived, put back what was switched) are `Native` of the system crate;
//! starting a program and the private file are `fs-lib-system-program`. No catalog, no signature decision, no commands on the
//! PATH, no menu entries. Written with AI help (Claude Sonnet 5.5).
#![deny(missing_docs)]
#![warn(clippy::pedantic)]
// `OsRefusal` is the one refusal type of the contract (as in the system crate).
#![allow(clippy::result_large_err)]

mod deb;
mod flags;
mod read;
mod tool;
mod waiting;

pub use deb::Deb;

#[cfg(all(test, unix))]
mod test_kit;
#[cfg(all(test, unix))]
mod test_stage;
#[cfg(all(test, unix))]
mod tests;
#[cfg(all(test, unix))]
mod tests_security;
