//! `fs-package-service`: the module packages behind the module kit. Its ONE responsibility: what this module installed
//! here (`package`) and the install jobs (`job`), as forms, and the commands `package.install`, `package.update`,
//! `package.uninstall`, `job.cancel`.
//!
//! SECURITY: these commands change the system as administrator. Every one is for a person only (`human_only` in
//! `catalog/commands.json`, enforced by the door) and only for the owner (`OwnerOnly`). An install command to the system is
//! built from `fs_package::Ready` and from nothing else.
//!
//! Not here: catalogs (the module catalog; see [`offers_of`]), package formats and system programs (the OS objects behind
//! [`OsObject`]).
//!
//! Pattern: Facade - this file only declares modules and re-exports.
#![deny(missing_docs)]
#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

mod actions;
mod adopt;
mod build;
mod catalog;
mod core;
mod desk;
mod handlers;
mod https;
mod job_row;
mod jobs;
mod listing;
#[cfg(feature = "maker")]
mod maker;
mod needs;
mod neighbour;
mod offer_view;
mod open;
mod order;
mod outside;
mod pages;
mod paging;
mod placing;
mod records;
mod removal;
mod resolve;
mod rpm;
mod shown;
mod start;
mod stored;
mod switch;
mod system;
mod types;
mod up_to_date;
mod why;

pub use build::build;
pub use core::PackagesCore;
pub use desk::{Desk, Parts as DeskParts};
pub use https::Https;
pub use listing::{Listed, NamesReply, NoNames, OfferNames};
#[cfg(feature = "maker")]
pub use maker::{PackagesMaker, maker};
pub use neighbour::{offer_names_of, offers_of};
pub use records::Records;
pub use rpm::RpmSystem;
pub use start::PackagesModule;
pub use system::{OsObject, fitting, this_host};
pub use types::{PACKAGE_STATES, type_registry};
