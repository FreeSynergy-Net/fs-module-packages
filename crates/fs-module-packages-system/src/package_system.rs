//! One way a system keeps packages.
//!
//! Pattern: Strategy - `rpm`, `deb`, `msi`, `own-files`. Lifted from `SystemFormat`, `Together` and `Prepared` of
//! `fs-lib-package-command` (dissolved in the kernel wave, decision 24.12.2026): the facts a system gives are here (state,
//! origin, launchable, the batch question), the rules around them (`Native`, commit) come to this crate next, the command
//! door and transactions go to `fs-module-packages`. Deviation: the three-valued state is `Presence` of the door (same values).

use std::ffi::OsStr;

use crate::OsRefusal;
use crate::PackageFiles;
use crate::Presence;
use crate::{Launch, Order, Origin, PackageName, RootRun, Version};

use crate::{PackageSystemName, PackageWork};

/// What the batch question answers for one name: its state and its origin, or why the system could not be asked.
pub type Fact = Result<(Presence, Origin), OsRefusal>;

/// The file of `order`, ready and proven to hold what the command names (M14): another package or version never reaches the system.
pub(crate) fn ready<'a, S: PackageSystem + ?Sized>(
    system: &'a S,
    order: &Order<'_>,
) -> Result<Box<dyn Prepared + 'a>, OsRefusal> {
    let file = system.prepare(order.name(), order.staged().bytes())?;
    let (held, held_version) = file.holds()?;
    if held != *order.name() || held_version != Some(order.version()) {
        return Err(OsRefusal::not_asked("not-the-named-package"));
    }
    Ok(file)
}

/// Pattern: Strategy - one system's packages.
pub trait PackageSystem: Send + Sync {
    /// The name of this system.
    fn name(&self) -> &PackageSystemName;

    /// What the system has under exactly this name.
    ///
    /// # Errors
    /// The system cannot be asked: never answered as `Absent`.
    fn state(&self, name: &PackageName) -> Result<Presence, OsRefusal>;

    /// Makes `bytes` ready to be installed. Nothing of the system changes.
    ///
    /// # Errors
    /// That could not be done.
    fn prepare<'a>(
        &'a self,
        name: &PackageName,
        bytes: &[u8],
    ) -> Result<Box<dyn Prepared + 'a>, OsRefusal>;

    /// Takes the installed package `name` away. The one elevated command of this step runs through `root`.
    ///
    /// # Errors
    /// The package manager did not do it.
    fn remove(&self, name: &PackageName, root: RootRun<'_>) -> Result<(), OsRefusal>;

    /// Whether a package manager of this system is at work now (its lock held, its transaction open). A host that replaces or restarts what a
    /// package manager is replacing waits for [`PackageWork::settled`]. Fail closed: the default is [`PackageWork::Unknown`], which counts as at work, so a
    /// system that has not said how it is read never reads as free. Never blocks: it looks, it does not wait.
    fn at_work(&self) -> PackageWork {
        PackageWork::Unknown
    }

    /// The files of `name` as the system's own record lists them, with the install scope (the record says it, never a guess). The
    /// name goes to the system tool as ONE argument after `--`, run through the proof of a `TrustedProgram`, never a shell. The host
    /// composes "is it running" from this and `Processes::running`. Fail closed: the default is `Unsupported`, and a record that
    /// cannot be listed or is over the bound is `CannotProve`, which counts as running.
    ///
    /// # Errors
    /// `Unsupported` (the default), or `CannotProve`.
    fn files(&self, _name: &PackageName) -> Result<PackageFiles, OsRefusal> {
        Err(OsRefusal::unsupported(
            "package.files",
            "this system lists no files",
        ))
    }

    /// Looks at the ordered file without changing anything: it holds what the command names. The default is the manager path
    /// (prepare, read what the file holds); a kind that does not hand a file to a manager overrides it.
    ///
    /// # Errors
    /// It is not what was ordered, or cannot be read.
    fn look(&self, order: &Order<'_>) -> Result<(), OsRefusal> {
        ready(self, order).map(drop)
    }

    /// Switches to the ordered version: ONE step of the system. The default is the manager path: prepare the file, check it
    /// holds what the command names, stop if the offer was withdrawn, install through the one elevated command of `root`. A kind
    /// that keeps versions side by side (tar.gz) overrides it. The rules around it (the fact of the way back, "it must have
    /// arrived") are `Native`'s.
    ///
    /// # Errors
    /// The refusal of the system; `Cancelled` when the staged file was withdrawn.
    fn apply(&self, order: &Order<'_>, root: RootRun<'_>) -> Result<(), OsRefusal> {
        let file = ready(self, order)?;
        if order.staged().withdrawn() {
            return Err(OsRefusal::cancelled());
        }
        file.install(root)
    }

    /// The versions of `name` the system still keeps beside the active one, which a downgrade may choose. The default keeps none.
    ///
    /// # Errors
    /// The record of what is kept cannot be read or is damaged: never guessed.
    fn kept(&self, _name: &PackageName) -> Result<Vec<Version>, OsRefusal> {
        Ok(Vec::new())
    }

    /// Makes a KEPT older version of `name` the active one. A DOWNGRADE: a separate word the person chooses explicitly, never
    /// called by a failed run (`Native::commit` and its put-back never reach it). Before switching the kind re-checks that the kept
    /// version's recorded proof still matches what is kept; a kept version whose proof fails is refused, never activated. Fail closed:
    /// the default is `Unsupported`.
    ///
    /// # Errors
    /// `Unsupported` (the default), or the refusal of the system.
    fn downgrade(
        &self,
        _name: &PackageName,
        _to: &Version,
        _root: RootRun<'_>,
    ) -> Result<(), OsRefusal> {
        Err(OsRefusal::unsupported(
            "package.downgrade",
            "this package system keeps no older version",
        ))
    }

    /// Tidies what a finished switch leaves beside the active version `version`. It removes only what the kind's own record names,
    /// below the kind's own tree (no link followed, never the active version). The default has nothing to tidy.
    ///
    /// # Errors
    /// The record is damaged: it refuses and never guesses.
    fn settle(&self, _name: &PackageName, _version: &Version) -> Result<(), OsRefusal> {
        Ok(())
    }

    /// Where the installed package `name` came from, as the package database the system itself checked records it (key id or
    /// fingerprint, repository hint). Never read from a file inside the package, argv or env. Fail closed: the default says
    /// [`Origin::Unknown`], which matches nothing, so a system that says nothing is never read as "ours".
    ///
    /// # Errors
    /// The system cannot be asked: that is no answer of [`Origin::Unknown`] either.
    fn origin(&self, _name: &PackageName) -> Result<Origin, OsRefusal> {
        Ok(Origin::Unknown)
    }

    /// The program of the installed package `name` a person may start, named from the package's own file list. Starts
    /// nothing. The default finds none.
    ///
    /// # Errors
    /// The system cannot be asked.
    fn launchable(&self, _name: &PackageName) -> Result<Option<Launch>, OsRefusal> {
        Ok(None)
    }

    /// The state and the origin of every name in ONE question (the batch question of `package.list`). The default asks the
    /// singles in order; a kind that can answer with one call of its package manager overrides it. One entry per name, in order.
    fn facts(&self, names: &[PackageName]) -> Vec<(PackageName, Fact)> {
        names
            .iter()
            .map(|name| {
                let both = self.state(name).and_then(|s| Ok((s, self.origin(name)?)));
                (name.clone(), both)
            })
            .collect()
    }

    /// How this system installs several files in ONE run; `None`: it cannot.
    fn together(&self) -> Option<&dyn Together> {
        None
    }
}

/// Pattern: Strategy - one run of the package manager for several files.
pub trait Together {
    /// Installs the files, named as [`Prepared::operand`] names them.
    ///
    /// # Errors
    /// The package manager did not do it.
    fn install(&self, files: &[&OsStr], root: RootRun<'_>) -> Result<(), OsRefusal>;
}

/// Pattern: RAII guard - a file that waits; dropping the value removes it.
pub trait Prepared {
    /// Name and version INSIDE the file; `None`: the version cannot be named.
    ///
    /// # Errors
    /// The file cannot be read.
    fn holds(&self) -> Result<(PackageName, Option<Version>), OsRefusal>;

    /// Installs the file.
    ///
    /// # Errors
    /// The package manager did not do it.
    fn install(&self, root: RootRun<'_>) -> Result<(), OsRefusal>;

    /// What the package manager is given for this file in a run of [`Together`].
    fn operand(&self) -> Option<&OsStr> {
        None
    }
}
