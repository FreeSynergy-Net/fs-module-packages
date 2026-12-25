//! Pattern: Template Method - the rules around ONE [`PackageSystem`]: the file is what the command names BEFORE the package
//! manager sees it, the system must be at that version AFTER a run that said it went well, a way back only to what the last
//! switch replaced, several packages in one run, and put back what was switched when not all arrive.
//!
//! Moved from `fs-lib-package-command` (`Native`, `commit`), which dissolved in the kernel wave (decision 24.12.2026). Pure rules:
//! this file touches no file and starts no program, the package system does. The door of a command (text is not believed,
//! arguments, transactions of a connection) stays in `fs-module-packages`.
//!
//! The fact of the way back is kept in memory only: a way back belongs to the same run, and without the fact nothing is ever taken
//! away. Going back to an older version is the person's decision and never done here.

use std::collections::BTreeMap;
use std::sync::Mutex;

use crate::{Order, OsRefusal, PackageName, PackageSystem, Prepared, Presence, Privilege, RootRun};

/// The rules of a package system, around any [`PackageSystem`].
pub struct Native<S: PackageSystem> {
    system: S,
    replaced: Mutex<BTreeMap<String, Presence>>,
}

/// What a package was before a commit.
pub(super) struct Start {
    before: Presence,
    earlier: Option<Presence>,
}

impl<S: PackageSystem + std::fmt::Debug> std::fmt::Debug for Native<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Native")
            .field("system", &self.system)
            .finish_non_exhaustive()
    }
}

/// Whether `now` says the package is installed at exactly `order`'s version.
pub(super) fn is_at(now: &Presence, order: &Order<'_>) -> bool {
    *now == Presence::present(&order.version().to_string())
}

impl<S: PackageSystem> Native<S> {
    /// The rules around `system`.
    #[must_use]
    pub fn new(system: S) -> Self {
        Self {
            system,
            replaced: Mutex::default(),
        }
    }

    /// The package system, for what it can do beside the commands.
    #[must_use]
    pub fn system(&self) -> &S {
        &self.system
    }

    /// What is there under `name`.
    ///
    /// # Errors
    /// The system cannot be asked: that is never answered as [`Presence::Absent`].
    pub fn state(&self, name: &PackageName) -> Result<Presence, OsRefusal> {
        self.system.state(name)
    }

    /// The file of `order`, ready and proven to hold what the command names (M14).
    pub(super) fn ready<'a>(
        &'a self,
        order: &Order<'_>,
    ) -> Result<Box<dyn Prepared + 'a>, OsRefusal> {
        crate::package_system::ready(&self.system, order)
    }

    /// Looks at the ordered file without changing anything: it holds what the command names.
    ///
    /// # Errors
    /// It is not what was ordered, or cannot be read.
    pub fn look(&self, order: &Order<'_>) -> Result<(), OsRefusal> {
        self.system.look(order)
    }

    /// Switches to the ordered version AND keeps what it replaces as the fact of the way back. When the fact cannot be kept,
    /// nothing is switched; a switch that fails and changes nothing leaves the earlier fact.
    ///
    /// # Errors
    /// The refusal of the system; `cancelled` when the staged file was withdrawn.
    pub fn place(&self, order: &Order<'_>, privilege: &dyn Privilege) -> Result<(), OsRefusal> {
        // a system that cannot be asked is not changed: nothing would say what the way back may do
        let before = self.system.state(order.name())?;
        let earlier = self.replaced(order.name());
        self.keep(order.name(), Some(before.clone()));
        match self.system.apply(order, RootRun::new(privilege)) {
            Ok(()) => match self.system.state(order.name()) {
                Ok(now) if is_at(&now, order) => Ok(()),
                _ => Err(OsRefusal::failed("not-as-asked")),
            },
            Err(refused) => {
                // a run that changed nothing leaves the earlier fact; one that did, or cannot be asked about, keeps the new
                if self
                    .system
                    .state(order.name())
                    .is_ok_and(|now| now == before)
                {
                    self.keep(order.name(), earlier);
                }
                Err(refused)
            }
        }
    }

    /// The versions of `name` the system keeps beside the active one.
    ///
    /// # Errors
    /// The record cannot be read.
    pub fn kept(&self, name: &PackageName) -> Result<Vec<crate::Version>, OsRefusal> {
        self.system.kept(name)
    }

    /// A DOWNGRADE to a kept older version, chosen by the person. It is never called by [`Native::commit`] or its put-back: a failed
    /// run never ends on an older version. The version must be one the system says it keeps; the kind re-checks its proof.
    ///
    /// # Errors
    /// `NotFound` when the version is not kept; the refusal of the system (`Unsupported` by default).
    pub fn downgrade(
        &self,
        name: &PackageName,
        to: &crate::Version,
        privilege: &dyn Privilege,
    ) -> Result<(), OsRefusal> {
        if !self.system.kept(name)?.contains(to) {
            return Err(OsRefusal::not_found("version-not-kept"));
        }
        let before = self.system.state(name)?;
        self.keep(name, Some(before));
        self.system.downgrade(name, to, RootRun::new(privilege))?;
        self.system.settle(name, to)
    }
}

mod together;
