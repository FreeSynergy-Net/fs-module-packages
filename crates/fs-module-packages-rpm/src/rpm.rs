//! The system `rpm`: the lines for `rpm` and `dnf`.
//!
//! Pattern: Strategy - [`Rpm`] is a kind of `PackageSystem` (see `system.rs`); the rules around it (the file is what was asked, it must
//! have arrived, put back what was switched) are `Native`'s of fs-core-os.
//!
//! Elevation: the ONE elevated command of a write step is `dnf`, built from the tool the trusted-program part of the node judges
//! (`tool::prove`, through the judge the composition root hands over) and typed
//! arguments (reviewed flags, `--`, files of the private place or a package name), run through the `RootRun` the step received: the
//! person is asked every time. A run starts only while the rpm db already trusts the pinned key; it never imports one.
//! Written with AI help (Claude Sonnet 5.5).

use std::path::{Path, PathBuf};

use fs_core_os::{
    Anchor, Answer, Argument, Fingerprint, OsRefusal as Refusal, Presence, PrivatePath, RepoId,
    RootRun, TrustedTool,
};
use fs_core_value::{PackageName, Version};
use fs_lib_system_program::{Commander, Ended, SystemCommander};

use crate::{flags, tool};

pub(crate) const RPM: &str = "/usr/bin/rpm";
const RPMKEYS: &str = "/usr/bin/rpmkeys";

pub(crate) fn failed(detail: &str) -> Refusal {
    Refusal::failed(detail)
}

/// A run of a program that ended with anything but 0 is a refusal naming the program and the code.
pub(crate) fn succeeded(program: &str, ended: &Ended) -> Result<(), Refusal> {
    if ended.code == Some(0) {
        return Ok(());
    }
    let code = ended
        .code
        .map_or_else(|| "signal".to_owned(), |c| c.to_string());
    Err(failed(&format!("{program} {code}: {}", ended.error_text())))
}

/// The `rpm` system: how `rpm` and `dnf` are spoken to.
///
/// `dnf` works in one transaction on the system; there is no tree of our own. Going back to an older version is the person's decision
/// (`dnf downgrade`), never done silently. A running `dnf` cannot be cancelled. The caller holds the package lock: two writes for one
/// package at the same time are not guarded here.
pub struct Rpm {
    dir: PathBuf,
    key: Fingerprint,
    /// The repositories to switch off for installs: data of the host, never user or package input.
    pub(crate) off: Vec<RepoId>,
    pub(crate) commander: Box<dyn Commander>,
    /// The judge of a system tool: the trusted-program part of the node of this build.
    trust: fn(&Path) -> Answer<TrustedTool>,
}

impl std::fmt::Debug for Rpm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Rpm")
            .field("dir", &self.dir)
            .finish_non_exhaustive()
    }
}

impl Rpm {
    /// The system. `dir` is a private folder for the file handed to `dnf`; `key` is the pin: every install run starts only while the
    /// rpm db already trusts it (`key-missing` otherwise), and no run ever imports a key. There is no object without a pin. `trust`
    /// is the trusted-program part of the node of this build (`|path| node.trusted_program().trust_tool(path)`): `dnf` is only run as
    /// the tool that part judged.
    #[must_use]
    pub fn new(dir: &Path, key: Fingerprint, trust: fn(&Path) -> Answer<TrustedTool>) -> Self {
        Self::with_commander(dir, key, trust, Box::new(SystemCommander))
    }

    /// The repositories `dnf` must not use for an install (for example the channel repository of the package host). A list of the
    /// composition root, never user or package input; ids `dnf` does not list are left out of a run, empty means no flag.
    #[must_use]
    pub fn switching_off(mut self, repositories: Vec<RepoId>) -> Self {
        self.off = repositories;
        self
    }

    pub(crate) fn with_commander(
        dir: &Path,
        key: Fingerprint,
        trust: fn(&Path) -> Answer<TrustedTool>,
        commander: Box<dyn Commander>,
    ) -> Self {
        Self {
            dir: std::path::absolute(dir).unwrap_or_else(|_| dir.to_owned()),
            key,
            off: Vec::new(),
            commander,
            trust,
        }
    }

    /// The private folder of the files handed to `dnf`.
    pub(crate) fn dir(&self) -> &Path {
        &self.dir
    }

    /// `dnf`, as the trusted-program part judges it now (on every run).
    pub(crate) fn dnf_tool(&self) -> Result<TrustedTool, Refusal> {
        tool::prove(self.trust)
    }

    /// A question to `rpm` (or another program of the person), as the person, never as root.
    pub(crate) fn ask_of(&self, program: &str, args: &[&str]) -> Result<Ended, Refusal> {
        self.commander.run(program, args).map_err(|e| failed(&e.0))
    }

    pub(crate) fn ask(&self, args: &[&str]) -> Result<Ended, Refusal> {
        self.ask_of(RPM, args)
    }

    /// `key-missing`: the key of the pin is not in the rpm db. Asked as the person (`rpmkeys --list`, no root); a run never imports a
    /// key, the person does it in one visible step. A db that cannot be asked also refuses.
    fn key_present(&self) -> Result<(), Refusal> {
        let ended = self.ask_of(RPMKEYS, &["--list"])?;
        let listed = ended.code == Some(0)
            && ended
                .out
                .lines()
                .any(|l| l.split_whitespace().next() == Some(self.key.as_str()));
        if listed {
            Ok(())
        } else {
            Err(failed("key-missing"))
        }
    }

    /// The arguments of ONE install of `files`: the reviewed flags, one `--disablerepo` per id of `off`, `--`, then each file, which
    /// must be a regular file of the private place.
    pub(crate) fn install_arguments(
        &self,
        files: &[&Path],
        off: &[RepoId],
    ) -> Result<Vec<Argument>, Refusal> {
        let place = Anchor::new(&self.dir).map_err(|e| Refusal::forbidden(&e.to_string()))?;
        let mut arguments = flags::before_positionals(&flags::INSTALL, off);
        for file in files {
            arguments.push(Argument::File(PrivatePath::new(&place, file)?));
        }
        Ok(arguments)
    }

    /// ONE run of `dnf` for all `files`: one transaction of the system, one confirmation. The pin is checked first: without the key
    /// nothing runs as root.
    pub(crate) fn install_files(&self, files: &[&Path], root: RootRun<'_>) -> Result<(), Refusal> {
        self.key_present()?;
        let off = self.known_off()?;
        let arguments = self.install_arguments(files, &off)?;
        tool::run(self.dnf_tool()?, arguments, root)
    }

    /// The arguments of the removal of `name`: the reviewed flags, `--`, the name (a plain name, never a file).
    pub(crate) fn remove_arguments(name: &PackageName) -> Vec<Argument> {
        let mut arguments = flags::before_positionals(&flags::REMOVE, &[]);
        arguments.push(Argument::Package(name.clone()));
        arguments
    }

    /// The version of the installed rpm called `name` (`0.1.0~rc.6` is read as `0.1.0-rc.6`), if there is one.
    #[must_use]
    pub fn installed_version(&self, name: &PackageName) -> Option<Version> {
        match fs_core_os::PackageSystem::state(self, name) {
            Ok(Presence::Present(version)) => Version::parse(version.as_str()).ok(),
            Ok(Presence::Absent | Presence::Unknown) | Err(_) => None,
        }
    }

    /// Which installed rpm the file belongs to (`name version-release`); `None` when none does or `rpm` cannot say. A cross-check,
    /// never to be believed over a list of our own.
    #[must_use]
    pub fn owner_of(&self, path: &Path) -> Option<String> {
        let path = std::path::absolute(path).ok()?;
        let args = [
            "-qf",
            "--qf",
            "%{NAME} %{VERSION}-%{RELEASE}\\n",
            "--",
            path.to_str()?,
        ];
        let ended = self.ask(&args).ok()?;
        let text = ended.out.trim();
        (ended.code == Some(0) && !text.is_empty()).then(|| text.to_owned())
    }
}
