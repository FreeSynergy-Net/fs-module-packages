//! Pattern: Adapter – own-files (`Native<OwnFiles>`) as the [`InstallTarget`]: a tree in a folder of the person, no root, no
//! package manager. The privilege it hands the system refuses every elevated run (own-files never asks for one).

use std::path::{Path, PathBuf};

use fs_core_os::{ElevatedRun, Finished, Native, Order, OsRefusal, Privilege, Staged};
use fs_core_value::{CheckedName as _, PackageName, Version};
use fs_module_packages_own_files::{OwnFiles, RunningCheck};

use crate::ports::{InstallTarget, PlaceRefused};
use crate::trusted_keys::TrustScope;

/// The own-files object over the tree below one folder.
pub struct OwnFilesTarget {
    system: Native<OwnFiles>,
    root: PathBuf,
}

struct NothingRuns;

impl RunningCheck for NothingRuns {
    fn is_running(&self, _: &str) -> bool {
        false
    }
}

struct NeverElevated;

impl Privilege for NeverElevated {
    fn ask(&self, _run: &ElevatedRun) -> Result<Finished, OsRefusal> {
        Err(OsRefusal::forbidden("own-files never runs elevated"))
    }
}

impl OwnFilesTarget {
    /// The target below `root` (made when missing).
    ///
    /// # Errors
    /// The refusal of the system when the object cannot be made.
    pub fn below(root: &Path) -> Result<Self, PlaceRefused> {
        let system =
            OwnFiles::new(root, Box::new(NothingRuns)).map_err(|refusal| told(&refusal))?;
        Ok(Self {
            system: Native::new(system),
            root: root.to_path_buf(),
        })
    }
}

fn told(refusal: &OsRefusal) -> PlaceRefused {
    PlaceRefused {
        code: refusal.code(),
        detail: refusal.detail().to_owned(),
    }
}

impl InstallTarget for OwnFilesTarget {
    fn scope(&self) -> TrustScope {
        TrustScope::OwnFolder
    }

    fn program_folder(&self, name: &str) -> Option<PathBuf> {
        // the folder the `current` link of the own-files tree names for the package (a name is one plain part, never a path)
        (!name.is_empty() && !name.contains(['/', '\\']) && name != ".." && name != ".")
            .then(|| self.root.join("current").join(name))
    }

    fn place(&self, name: &str, version: &str, staged: &Staged) -> Result<(), PlaceRefused> {
        let bad = |code| PlaceRefused {
            code,
            detail: format!("{name} {version}"),
        };
        let package = PackageName::parse(name).map_err(|_| bad("bad-name"))?;
        let version = Version::parse(version).map_err(|_| bad("bad-version"))?;
        self.system
            .place(
                &Order::new(&package, version, staged, "offer"),
                &NeverElevated,
            )
            .map_err(|refusal| told(&refusal))
    }
}
