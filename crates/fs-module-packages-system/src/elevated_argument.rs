//! The arguments of an elevated run, typed.
//!
//! Pattern: Value Object (parse, don't validate) - an argument of a program that runs as root is one of THREE things, never a
//! string: a word compiled into the program (`Flag`), the name of a package (`Package`), or a file inside the person's private
//! place (`File`). Nothing a person or a network typed reaches the command line as free text, so no argument can open a new
//! option, a second command or a path outside the place.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::{Anchor, OsRefusal, PackageName, RepoId};

/// Pattern: Value Object - a regular file that lies inside a private place: below the place (the place itself is a folder, so never one) and no
/// `.` part, no link at any level (the path IS the real path), and a file, not a folder. It is absolute, so it can never start with `-`
/// and be read as an option.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrivatePath(PathBuf);

impl PrivatePath {
    /// The file `path` in `place`.
    ///
    /// # Errors
    /// `Forbidden`: the path is not below the place, climbs, goes through a link, or is not a regular file.
    pub fn new(place: &Anchor, path: &Path) -> Result<Self, OsRefusal> {
        // the path must BE its own real path: no `..`, no `.`, no link at any level, no relative form (compared as text, because
        // the parts of a path hide a `.` in the middle)
        let real = std::fs::canonicalize(path)
            .map_err(|_| OsRefusal::forbidden("the file cannot be read"))?;
        if real.as_os_str() != path.as_os_str() {
            return Err(OsRefusal::forbidden(
                "the path is not its own real path (a link, a `.` or `..` part, or relative)",
            ));
        }
        if !place.holds(&real) {
            return Err(OsRefusal::forbidden(
                "the file is not inside the private place",
            ));
        }
        let regular = std::fs::symlink_metadata(&real).is_ok_and(|m| m.is_file());
        if !regular {
            return Err(OsRefusal::forbidden("the file is not a regular file"));
        }
        Ok(Self(real))
    }

    /// The path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.0
    }
}

/// Pattern: Value Object - ONE argument of an elevated run. Closed: there is no variant for free text.
///
/// ```compile_fail
/// // a free string is no argument
/// let _ = fs_module_packages_system::Argument::Flag(String::from("--anything"));
/// ```
///
/// ```compile_fail
/// // and an elevated run takes no list of strings
/// fn run(tool: fs_module_packages_system::TrustedProgram) {
///     let _ = fs_module_packages_system::ElevatedRun::new(tool, vec![std::ffi::OsString::from("x")]);
/// }
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Argument {
    /// A word compiled into the program (`install`, `-y`): only a `&'static str`, so no run-time text can be one. The word `--`
    /// is no flag: it is written [`EndOfOptions`](Self::EndOfOptions), so a run can be counted and checked for it.
    Flag(&'static str),
    /// The marker `--`: every argument after it is read as a positional, never as an option. At most one per run, and it stands
    /// before the first package or file (refused otherwise, when the run is built).
    EndOfOptions,
    /// The name of a package: a plain name that cannot start with `-` or `.`.
    Package(PackageName),
    /// A file of the private place.
    File(PrivatePath),
    /// `--disablerepo=<id>`: one repository of the package tool that is switched off for this run (the ids are data of the composition
    /// root, checked as [`RepoId`]). An option, so it stands before the end-of-options marker (refused after it, when the run is built).
    DisableRepo(RepoId),
}

impl Argument {
    /// What the program receives.
    #[must_use]
    pub fn rendered(&self) -> OsString {
        match self {
            Self::Flag(word) => OsString::from(*word),
            Self::EndOfOptions => OsString::from("--"),
            Self::Package(name) => OsString::from(name.as_str()),
            Self::File(file) => file.path().as_os_str().to_owned(),
            Self::DisableRepo(id) => OsString::from(format!("--disablerepo={}", id.as_str())),
        }
    }
}
