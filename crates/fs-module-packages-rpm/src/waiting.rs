//! An `rpm` file that waits in the private folder.
//!
//! Pattern: RAII guard - dropping a [`Waiting`] removes the file (`PrivateFile`). It reads what the file holds with `rpm -qp` and hands
//! it to `dnf` as the one elevated command. Written with AI help (Claude Sonnet 5.5).

use std::ffi::OsStr;

use fs_core_os::{OsRefusal as Refusal, Prepared, RootRun};
use fs_core_value::{CheckedName as _, PackageName, Version};
use fs_lib_system_program::PrivateFile;

use crate::answers::{NAME_AND_VERSION, held};
use crate::rpm::{Rpm, failed, succeeded};

/// An `rpm` file that waits in the private folder; dropping it removes the file.
pub(crate) struct Waiting<'a> {
    of: &'a Rpm,
    file: PrivateFile,
}

impl<'a> Waiting<'a> {
    pub(crate) fn new(of: &'a Rpm, file: PrivateFile) -> Self {
        Self { of, file }
    }

    fn path(&self) -> Result<&str, Refusal> {
        self.file
            .path()
            .to_str()
            .ok_or_else(|| failed("path-not-utf8"))
    }
}

impl Prepared for Waiting<'_> {
    /// `--nomanifest`: a file that is no package is never read as a list of other packages.
    fn holds(&self) -> Result<(PackageName, Option<Version>), Refusal> {
        let args = [
            "-qp",
            "--nomanifest",
            "--qf",
            NAME_AND_VERSION,
            self.path()?,
        ];
        let ended = self.of.ask(&args)?;
        succeeded("rpm", &ended)?;
        let (name, version) = held(&ended.out).ok_or_else(|| failed("unreadable-package"))?;
        let name = PackageName::parse(name).map_err(|_| failed("unreadable-package"))?;
        Ok((name, Version::parse(version).ok()))
    }

    /// A local rpm needs no fresh repository metadata (see the flags); the private file has an absolute path and stands after `--`.
    fn install(&self, root: RootRun<'_>) -> Result<(), Refusal> {
        self.of.install_files(&[self.file.path()], root)
    }

    fn operand(&self) -> Option<&OsStr> {
        Some(self.file.path().as_os_str())
    }
}
