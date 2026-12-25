//! The files of one package, as the package system lists them.
//!
//! Pattern: Value Object - built by one constructor that checks the list, never filled field by field. The paths are the system's
//! own record (rpm, dpkg, the package database), never a guess. The INSTALL SCOPE says whose package it is; a family may skip the
//! processes of other users only for [`InstallScope::ThisUser`] (rule of the advisors, 24.12.2026).

use std::path::{Component, PathBuf};

use crate::OsRefusal;

/// The most files one list may hold. A code floor: a longer record is refused (`CannotProve`, which counts as running), never cut.
pub const MAX_FILES: usize = 200_000;

/// Whose package it is, taken from the package system's record and never guessed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InstallScope {
    /// Installed for the whole system (the default and the fail-closed value): any user may run it.
    #[default]
    System,
    /// Installed for this person only: other users' processes may be skipped IF the install root is not readable or executable
    /// by others (mode and owner read once by the family).
    ThisUser,
}

/// Pattern: Value Object - the files of one package and its install scope.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PackageFiles {
    paths: Vec<PathBuf>,
    scope: InstallScope,
}

impl PackageFiles {
    /// The files `paths` of a package of `scope`.
    ///
    /// # Errors
    /// `CannotProve`: more than [`MAX_FILES`] paths, or a path that is not absolute, holds `..`, a current-folder part or a NUL.
    pub fn new(paths: Vec<PathBuf>, scope: InstallScope) -> Result<Self, OsRefusal> {
        if paths.len() > MAX_FILES {
            return Err(OsRefusal::cannot_prove(
                "the list of files is longer than the bound",
            ));
        }
        for path in &paths {
            let bytes = path.as_os_str().as_encoded_bytes();
            let clean = path.is_absolute()
                && !bytes.contains(&0)
                && bytes
                    .split(|byte| matches!(byte, b'/' | b'\\'))
                    .all(|part| part != b"." && part != b"..")
                && path
                    .components()
                    .all(|part| !matches!(part, Component::ParentDir | Component::CurDir));
            if !clean {
                return Err(OsRefusal::cannot_prove(
                    "a path of the package record is not a plain absolute path",
                ));
            }
        }
        Ok(Self { paths, scope })
    }

    /// The files.
    #[must_use]
    pub fn paths(&self) -> &[PathBuf] {
        &self.paths
    }

    /// Whose package it is.
    #[must_use]
    pub fn scope(&self) -> InstallScope {
        self.scope
    }
}
