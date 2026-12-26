//! `Rpm` as a `PackageSystem`: what `rpm` says of what is installed, and the one elevated command of `dnf`.
//!
//! Pattern: Strategy - [`Rpm`] is a kind of `PackageSystem`, name `rpm`; the facts it gives are the state, the origin (`origin.rs`), the
//! files of a package and the program a package ships (`launchable.rs`). What it does not say stays the fail-closed default of the trait
//! (`at_work`, kept versions, downgrade). Written with AI help (Claude Sonnet 5.5).

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use fs_kernel_types::contract_name::CheckedName as _;
use fs_lib_system_program::PrivateFile;
use fs_module_packages_system::{
    InstallScope, Launch, Origin, OsRefusal as Refusal, PackageFiles, PackageName, PackageSystem,
    PackageSystemName, Prepared, Presence, RootRun, Together,
};

use crate::answers::{NAME_AND_VERSION, installed, says_not_installed};
use crate::rpm::{Rpm, failed, succeeded};
use crate::{launchable, tool, waiting::Waiting};

impl Together for Rpm {
    fn install(&self, files: &[&OsStr], root: RootRun<'_>) -> Result<(), Refusal> {
        let files: Vec<&Path> = files.iter().copied().map(Path::new).collect();
        self.install_files(&files, root)
    }
}

impl Rpm {
    /// The files of the package (`rpm -ql`, as the person). A record that cannot be listed, names no plain absolute path (also
    /// `(contains no files)`) or is over the bound is `CannotProve`.
    fn files_of(&self, name: &PackageName) -> Result<Vec<PathBuf>, Refusal> {
        let ended = self
            .ask(&["-ql", "--", name.as_str()])
            .map_err(|e| Refusal::cannot_prove(e.detail()))?;
        succeeded("rpm", &ended).map_err(|e| Refusal::cannot_prove(e.detail()))?;
        let files: Vec<PathBuf> = ended.out.lines().map(PathBuf::from).collect();
        if files.is_empty() {
            return Err(Refusal::cannot_prove("rpm lists no file of the package"));
        }
        Ok(files)
    }
}

impl PackageSystem for Rpm {
    fn name(&self) -> &PackageSystemName {
        static NAME: std::sync::OnceLock<PackageSystemName> = std::sync::OnceLock::new();
        NAME.get_or_init(|| {
            PackageSystemName::parse("rpm")
                .unwrap_or_else(|_| unreachable!("`rpm` is a plain name"))
        })
    }

    /// Only an answer for exactly this name counts (`rpm -q` also takes `name-version`). Nothing is there only when `rpm` says so in
    /// its own words and reports no error beside it: exit code 1 alone also ends a broken query.
    fn state(&self, name: &PackageName) -> Result<Presence, Refusal> {
        let ended = self.ask(&["-q", "--qf", NAME_AND_VERSION, "--", name.as_str()])?;
        let unclear = || failed(&format!("rpm: {}", ended.error_text()));
        match ended.code {
            Some(0) => installed(&ended.out, name).ok_or_else(unclear),
            Some(1) if says_not_installed(&ended, name) => Ok(Presence::Absent),
            _ => Err(unclear()),
        }
    }

    fn prepare<'a>(
        &'a self,
        _name: &PackageName,
        bytes: &[u8],
    ) -> Result<Box<dyn Prepared + 'a>, Refusal> {
        let file =
            PrivateFile::write(self.dir(), "rpm", bytes).map_err(|e| failed(&e.to_string()))?;
        Ok(Box::new(Waiting::new(self, file)))
    }

    fn remove(&self, name: &PackageName, root: RootRun<'_>) -> Result<(), Refusal> {
        tool::run(self.dnf_tool()?, Self::remove_arguments(name), root)
    }

    /// The record of `rpm -ql`, for the whole system (an rpm is never a package of one person).
    fn files(&self, name: &PackageName) -> Result<PackageFiles, Refusal> {
        PackageFiles::new(self.files_of(name)?, InstallScope::System)
    }

    fn origin(&self, name: &PackageName) -> Result<Origin, Refusal> {
        self.origin_of(name)
    }

    fn launchable(&self, name: &PackageName) -> Result<Option<Launch>, Refusal> {
        let bin = [Path::new("/usr/bin")];
        Ok(launchable::find(name, &self.files_of(name)?, &bin, 0))
    }

    fn together(&self) -> Option<&dyn Together> {
        Some(self)
    }
}
