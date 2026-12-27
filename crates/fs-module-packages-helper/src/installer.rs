//! The package system of this helper: `rpm` through the OS part, with the direct privilege.
//!
//! Pattern: Adapter (Installer over `Native<Rpm>`) - the kind is `fs_os_linux::packages::rpm::Rpm`, sealed (no weak dependencies, a
//! private stage folder owned by root for the file handed to `dnf`, no repository switched off, no key imported). `Native::place` does
//! the rules around it (state before and after, the way back); the root run is a `DirectRoot`, so the typed `ElevatedRun` and its closed
//! flag list still stand between the plan and the program.

use std::fs;
use std::os::unix::fs::{DirBuilderExt as _, MetadataExt as _, PermissionsExt as _};
use std::path::Path;

use fs_core_os::{Native, Order, OsRefusal};
use fs_os_linux::packages::rpm::Rpm;

use crate::Installer;
use crate::root::DirectRoot;

/// The private place for the file `dnf` is handed (root, mode 0700).
pub const STAGE_DIR: &str = "/var/lib/freesynergy/install-stage";

/// The rpm kind with the direct privilege.
pub struct RpmInstaller {
    native: Native<Rpm>,
    privilege: DirectRoot,
}

impl RpmInstaller {
    /// The installer with its stage folder at `dir`, made when it is not there; the folder must be owned by root and closed to others.
    ///
    /// # Errors
    /// `Forbidden`: the folder cannot be made, is not owned by root or is open to group or others.
    pub fn at(dir: &Path) -> Result<Self, OsRefusal> {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
            .map_err(|_| OsRefusal::forbidden("the stage folder cannot be made"))?;
        let facts = fs::symlink_metadata(dir)
            .map_err(|_| OsRefusal::forbidden("the stage folder cannot be read"))?;
        if !facts.is_dir() || facts.uid() != 0 || facts.permissions().mode().trailing_zeros() < 6 {
            return Err(OsRefusal::forbidden(
                "the stage folder is not root's and closed",
            ));
        }
        Ok(Self {
            native: Native::new(Rpm::sealed(dir, &[])?),
            privilege: DirectRoot::new(),
        })
    }
}

impl Installer for RpmInstaller {
    fn place(&self, order: &Order<'_>) -> Result<(), OsRefusal> {
        self.native.place(order, &self.privilege)
    }
}
