//! The package system of this helper: `rpm` through the OS part, with the direct privilege.
//!
//! Pattern: Adapter (Installer over `Native<Rpm>`) - the kind is `fs_os_linux::packages::rpm::Rpm`, sealed (no weak dependencies, a
//! private stage folder owned by root for the file handed to `dnf`, no repository switched off, no key imported). `Native::place` does
//! the rules around it (state before and after, the way back); the root run is a `DirectRoot`, so the typed `ElevatedRun` and its closed
//! flag list still stand between the plan and the program.

use std::fs;
use std::os::unix::fs::{DirBuilderExt as _, MetadataExt as _, PermissionsExt as _};
use std::path::Path;

use fs_core_os::{Native, Order, OsRefusal, PathFloor, PathTarget, this_node};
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
    /// The installer with its stage folder at `dir`, made when it is not there: the WHOLE way to it is judged by the trusted-path part with
    /// the floor of root's own state (every part root-owned, closed to others, no link, below `/var/lib/freesynergy`), and the folder itself
    /// must be closed to group and others.
    ///
    /// # Errors
    /// `Forbidden`: the folder cannot be made, or a part of its way is not root's state.
    pub fn at(dir: &Path) -> Result<Self, OsRefusal> {
        let refuse = || OsRefusal::forbidden("the stage folder is not root's state");
        let node = this_node();
        let parent = dir.parent().ok_or_else(refuse)?;
        node.trusted_path()
            .judge(parent, &PathFloor::RootState, PathTarget::Folder)
            .map_err(|_| refuse())?;
        match fs::DirBuilder::new().mode(0o700).create(dir) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(_) => return Err(refuse()),
        }
        node.trusted_path()
            .judge(dir, &PathFloor::RootState, PathTarget::Folder)
            .map_err(|_| refuse())?;
        let facts = fs::symlink_metadata(dir).map_err(|_| refuse())?;
        if !facts.is_dir() || facts.uid() != 0 || facts.permissions().mode().trailing_zeros() < 6 {
            return Err(refuse());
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
