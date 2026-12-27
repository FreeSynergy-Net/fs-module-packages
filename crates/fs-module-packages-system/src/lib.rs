//! The plan of ONE install: what the package service writes and the install helper reads, once ([`InstallPlan`]).
//!
//! The package system itself (the `PackageSystem` trait, the typed package values, the elevation path and `Native`) is the part
//! `package_system` of `fs-core-os`; this crate keeps only the record of one install plan, which is no part of the OS.

#![deny(missing_docs)]
#![warn(clippy::pedantic)]
#![allow(clippy::result_large_err)]

mod install_plan;

pub use install_plan::{DetachedSignature, InstallPlan, SIGNATURE_MAX};
