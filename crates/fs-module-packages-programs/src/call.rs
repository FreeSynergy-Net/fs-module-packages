//! The call that carries the programs of one package.
//!
//! Pattern: Value Object (built once, checked once). The text form is the one the workflow host reads: the programs as ONE text of
//! names separated by single spaces.
use fs_module_packages_system::PackageName;

use fs_core_value::{CheckedName, ProgramName};

/// The most programs one package may own in one call.
pub const MAX_PROGRAMS: usize = 16;

/// Why a list of programs is no call.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ProgramsRefusal {
    /// A package with no program has nothing to push (it refuses every `for`; the caller does not call).
    None,
    /// More than [`MAX_PROGRAMS`].
    TooMany,
    /// The same program twice.
    Twice(String),
}

/// The programs of one checked package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgramsCall {
    package: PackageName,
    programs: Vec<ProgramName>,
}

impl ProgramsCall {
    /// The call of `package` with the programs of its VERIFIED declaration.
    ///
    /// # Errors
    /// No program, more than [`MAX_PROGRAMS`], or a duplicate; nothing is built.
    pub fn new(package: PackageName, programs: Vec<ProgramName>) -> Result<Self, ProgramsRefusal> {
        if programs.is_empty() {
            return Err(ProgramsRefusal::None);
        }
        if programs.len() > MAX_PROGRAMS {
            return Err(ProgramsRefusal::TooMany);
        }
        for (at, program) in programs.iter().enumerate() {
            if programs[..at].contains(program) {
                return Err(ProgramsRefusal::Twice(program.as_str().to_owned()));
            }
        }
        Ok(Self { package, programs })
    }

    /// The package.
    #[must_use]
    pub fn package(&self) -> &PackageName {
        &self.package
    }

    /// The programs, in the order of the declaration.
    #[must_use]
    pub fn programs(&self) -> &[ProgramName] {
        &self.programs
    }

    /// The programs as the workflow host reads them: single spaces between the names.
    #[must_use]
    pub fn programs_text(&self) -> String {
        let names: Vec<&str> = self.programs.iter().map(ProgramName::as_str).collect();
        names.join(" ")
    }
}
