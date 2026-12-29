//! Pattern: Strategy - the own-files kind of a package system: the tree under `root`. Layout: `root/packages/<name>/<version>/`
//! holds the files, `root/current/<name>` is a symlink to the active version. Switching is one atomic rename of a new symlink;
//! old versions stay for the way back. An archive is unpacked into a fresh sibling folder and renamed into place, so a version
//! that is installed is never touched again. Only plain files and folders are accepted: link entries are refused by the reader.
//! Written with AI help (Claude Sonnet 5.5).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use fs_core_os::{OsRefusal, PackageSystemName, Presence};
use fs_core_value::Version;

use crate::RunningCheck;
use crate::ledger::Replaced;
use crate::told::from_io;

/// The name of this system, as the contract spells it.
pub const NAME: &str = "own-files";

/// The own-files object of the tree under `root`.
///
/// The caller holds the package lock: two writes for one package at the same time are not guarded here.
pub struct OwnFiles {
    pub(crate) name: PackageSystemName,
    pub(crate) root: PathBuf,
    pub(crate) running: Box<dyn RunningCheck>,
}

impl std::fmt::Debug for OwnFiles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OwnFiles")
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

impl OwnFiles {
    /// The object for the tree under `root`; `running` says whether a program may be taken away.
    ///
    /// # Errors
    /// The name of the system is refused by the contract (cannot happen for [`NAME`]; no panic, so it is a refusal).
    pub fn new(root: &Path, running: Box<dyn RunningCheck>) -> Result<Self, OsRefusal> {
        let name = PackageSystemName::parse(NAME)
            .map_err(|_| OsRefusal::failed("the name of the system is refused"))?;
        // Absolute, so the `current` links do not depend on the working directory.
        let root = std::path::absolute(root).unwrap_or_else(|_| root.to_owned());
        Ok(Self {
            name,
            root,
            running,
        })
    }

    pub(crate) fn dir(&self, name: &str, v: &Version) -> PathBuf {
        self.root.join("packages").join(name).join(v.to_string())
    }

    fn link(&self, name: &str) -> PathBuf {
        self.root.join("current").join(name)
    }

    /// The folder of `version`, which a downgrade needs.
    pub(crate) fn kept_dir(&self, name: &str, version: &Version) -> Result<PathBuf, OsRefusal> {
        let dir = self.dir(name, version);
        if dir.is_dir() {
            Ok(dir)
        } else {
            Err(OsRefusal::not_found("previous-version-gone"))
        }
    }

    /// What a switch of the link would replace now; `None`: that cannot be said (the link points elsewhere or cannot be read).
    pub(crate) fn replaces(&self, name: &str) -> Option<Replaced> {
        match fs::read_link(self.link(name)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Some(None),
            Err(_) => None,
            Ok(t) => {
                let version = t
                    .file_name()?
                    .to_str()
                    .and_then(|t| Version::parse(t).ok())?;
                (t == self.dir(name, &version)).then_some(Some(version))
            }
        }
    }

    /// What the `current` link says is there.
    pub(crate) fn active(&self, name: &str) -> Result<Presence, OsRefusal> {
        match fs::read_link(self.link(name)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Presence::Absent),
            Err(e) => Err(from_io(&e)),
            Ok(_) => Ok(self
                .replaces(name)
                .flatten()
                .map_or(Presence::Unknown, |v| Presence::present(&v.to_string()))),
        }
    }

    pub(crate) fn point_current(&self, name: &str, target: &Path) -> io::Result<()> {
        let cur = self.root.join("current");
        fs::create_dir_all(&cur)?;
        let tmp = cur.join(format!(".{name}.new.{}", std::process::id()));
        let _ = fs::remove_file(&tmp);
        crate::platform::symlink(target, &tmp)?;
        fs::rename(&tmp, self.link(name))
    }
}
