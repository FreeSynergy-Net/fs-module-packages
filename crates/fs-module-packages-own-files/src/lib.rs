//! The own-files package kind (tar.gz) of FreeSynergy. Pattern: Strategy ([`OwnFiles`] is a kind of
//! `fs_module_packages_system::PackageSystem`, name `own-files`).
//!
//! One responsibility: the install side of a tar.gz. Unpack the staged, verified bytes below the user's own tree, keep the list of
//! the files put there, judge that list, take the way back, remove the package again. The READING of the archive (hostile input:
//! bounds, paths, links, duplicates, trailing bytes) is `fs-format-targz`; here its entries are only written. No catalog, no
//! signature decision, no commands on the PATH, no menu entries. The rules around a package system (the file is what was asked,
//! it must have arrived, put back what was switched) are `fs_module_packages_system::Native`; the command door is the module's.
//!
//! Written with AI help (Claude Sonnet 5.5).
#![deny(missing_docs)]
#![warn(clippy::pedantic)]
// `OsRefusal` is the one refusal type of the contract, returned as it is.
#![allow(clippy::result_large_err)]

mod facts;
mod files_list;
mod launch;
mod ledger;
mod manifest;
mod own_judge;
mod owner;
mod package_system;
mod platform;
mod record;
mod remove;
mod switch;
mod system;
mod told;
mod unpack;
mod verify;

pub use files_list::collect;
pub use manifest::{Basis, FileRecord, Manifest, ManifestStore, StoreError};
pub use owner::{Owner, owner};
pub use record::{adopt_missing, record_install};
pub use remove::{RemoveError, RunningCheck, remove};
pub use system::{NAME, OwnFiles};
pub use verify::{Report, Verdict, verify};
