//! The four ports of the helper: where the plan lives, who installs, and where the reasons go.
//!
//! Pattern: Port - each is a small trait the real helper fills with the OS parts and the rows fill with a double.

use fs_core_os::{Order, OsRefusal, PlanId};
use fs_module_packages_plan::StagedName;

/// The two files of one plan: the plan bytes and their detached signature.
#[derive(Debug)]
pub struct PlanFiles {
    /// The plan file, as written (at most the size the verifier allows).
    pub plan: Vec<u8>,
    /// The detached binary signature over the plan.
    pub signature: Vec<u8>,
}

/// A store answered no: nothing was there, or what was there was not trusted. One value, no reason (the reason goes to the audit).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoreRefused;

/// The private place of the person who asked, read as that person.
pub trait PlanStore {
    /// The plan and its signature for `id`.
    ///
    /// # Errors
    /// [`StoreRefused`]: the place, a file or the name is not what a private plan place holds.
    fn plan_files(&self, id: PlanId) -> Result<PlanFiles, StoreRefused>;

    /// The staged file `name` of the same place, read once, at most `limit` bytes.
    ///
    /// # Errors
    /// [`StoreRefused`]: the file is not there, not a plain file of the place, or longer than `limit`.
    fn staged_file(&self, name: &StagedName, limit: u64) -> Result<Vec<u8>, StoreRefused>;
}

/// The package system of the family, with the privilege of the helper itself (it already is root: no second prompt).
pub trait Installer {
    /// Places the staged file of `order`.
    ///
    /// # Errors
    /// The refusal of the package system.
    fn place(&self, order: &Order<'_>) -> Result<(), OsRefusal>;
}

/// Where the reason of a refusal goes: the log of the helper, never the answer.
pub trait Audit {
    /// Writes one line for the audit.
    fn note(&self, line: &str);
}
