//! Pattern: Port – the ONE question the starter asks the installer: what is installed of the program `name`? The answer is read from the
//! installed record the installer wrote (never from the file system, never from the package): the program's version, its frontends
//! (name, whether it opens in without a choice, the engine its header names) and the module needs (name and version range), or one
//! closed word that says why not.
//!
//! The answer holds plain text and plain lists only: no type of a format crate crosses this port, so the starter never needs the readers
//! of the program file or the frontend file.
//!
//! # Guarantees
//! 1. A program the person has no installed record for is `not-installed`; a record whose package was removed (`installed` not set) too.
//! 2. A record that carries a refusal word of the install (`program-refused`, `program-missing`, `program-mismatch`, `frontend-refused`,
//!    `frontend-missing`) gives exactly that word and NO facts: the start refuses such a record.
//! 3. A record this crate did not write in this shape (a field missing or a list that does not read back) is `record-unreadable`: never
//!    guessed, never repaired.
//! 4. The fields are read under the names the host serves: the sheet spells `programFrontends`, the host answers `program-frontends`.
//! 5. The record is read as the person who asks (the stamp of the call), the same way it is written.

use fs_door_client::Verified;

use crate::program_read::{
    FRONTEND_MISSING, FRONTEND_REFUSED, MISMATCH, MISSING, NEEDS_NOT_DECLARED, REFUSED,
};

/// The word when nothing installed is known for the program.
pub const NOT_INSTALLED: &str = "not-installed";
/// The word when the record is not in the shape this crate writes.
pub const RECORD_UNREADABLE: &str = "record-unreadable";

/// One frontend of an installed program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledFrontend {
    /// The frontend's name.
    pub name: String,
    /// Whether it is the one the program opens in without a choice.
    pub start: bool,
    /// The engine its header names; `None` when the header names none (the one engine of today).
    pub engine: Option<String>,
}

/// One module an installed program needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledNeed {
    /// The module's name.
    pub module: String,
    /// The versions of it the program works with, as text (`>=0.1.1, <0.2.0`).
    pub requires: String,
}

/// What the program file declares about the modules the program needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InstalledNeeds {
    /// The program file names no module: nothing is said about needs (never read as "needs nothing").
    NotDeclared,
    /// The modules named, in the order of the program file.
    Declared(Vec<InstalledNeed>),
}

/// What is installed of one program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledProgram {
    /// The package name the record is kept under (`fs-<program>`).
    pub package: String,
    /// The installed version.
    pub version: String,
    /// The frontends, in the order of the program file.
    pub frontends: Vec<InstalledFrontend>,
    /// The module needs.
    pub needs: InstalledNeeds,
    /// The SHA-256 of the program file as the installer read it, lower-case hex.
    pub sha256: String,
}

/// Why nothing is known: one closed word, never a sentence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProgramRefusal(pub &'static str);

impl ProgramRefusal {
    /// The word.
    #[must_use]
    pub const fn word(self) -> &'static str {
        self.0
    }
}

/// Where the starter asks what is installed.
pub trait InstalledPrograms: Send + Sync {
    /// What is installed of the program `program` (its name without `fs-`) for the person of `call`.
    ///
    /// # Errors
    /// [`ProgramRefusal`]: `not-installed`, the word the install left (`program-refused`, `program-missing`, `program-mismatch`,
    /// `frontend-refused`, `frontend-missing`), or `record-unreadable`.
    fn installed_program(
        &self,
        call: &Verified,
        program: &str,
    ) -> Result<InstalledProgram, ProgramRefusal>;
}

/// The words an install leaves in the field `program` instead of `read`.
const LEFT_WORDS: [&str; 5] = [
    REFUSED,
    MISSING,
    MISMATCH,
    FRONTEND_REFUSED,
    FRONTEND_MISSING,
];

/// The facts of a record, read back from its fields: `fields` are the name and text of every field of the record.
///
/// # Errors
/// [`ProgramRefusal`] as the trait says.
pub fn program_of_record(fields: &[(String, String)]) -> Result<InstalledProgram, ProgramRefusal> {
    let get = |name: &str| {
        fields
            .iter()
            .find(|(field, _)| field == name)
            .map(|(_, text)| text.as_str())
    };
    if get("installed") != Some("1") {
        return Err(ProgramRefusal(NOT_INSTALLED));
    }
    let unreadable = ProgramRefusal(RECORD_UNREADABLE);
    let state = get("program").ok_or(unreadable)?;
    if let Some(word) = LEFT_WORDS.iter().find(|word| **word == state) {
        return Err(ProgramRefusal(word));
    }
    if state != "read" {
        return Err(unreadable);
    }
    let package = get("package").ok_or(unreadable)?;
    let version = get("version").ok_or(unreadable)?;
    let sha256 = get("program-sha256").ok_or(unreadable)?;
    let frontends = frontends_of(get("program-frontends").ok_or(unreadable)?).ok_or(unreadable)?;
    let needs = needs_of(get("program-modules").ok_or(unreadable)?).ok_or(unreadable)?;
    Ok(InstalledProgram {
        package: package.to_owned(),
        version: version.to_owned(),
        frontends,
        needs,
        sha256: sha256.to_owned(),
    })
}

/// `<frontend>[ engine=<engine>][ (start)]` entries, joined by `;`.
fn frontends_of(text: &str) -> Option<Vec<InstalledFrontend>> {
    text.split(';')
        .map(|entry| {
            let (entry, start) = entry
                .strip_suffix(" (start)")
                .map_or((entry, false), |rest| (rest, true));
            let (name, engine) = match entry.split_once(" engine=") {
                Some((name, engine)) => (name, Some(engine)),
                None => (entry, None),
            };
            let plain = |word: &str| !word.is_empty() && !word.contains([' ', ';', '(', ')', '=']);
            (plain(name) && engine.is_none_or(plain)).then(|| InstalledFrontend {
                name: name.to_owned(),
                start,
                engine: engine.map(str::to_owned),
            })
        })
        .collect()
}

/// `<module> <range>` entries, joined by `;`, or the words that say the program file names no module.
fn needs_of(text: &str) -> Option<InstalledNeeds> {
    if text == NEEDS_NOT_DECLARED {
        return Some(InstalledNeeds::NotDeclared);
    }
    text.split(';')
        .map(|entry| {
            let (module, requires) = entry.split_once(' ')?;
            (!module.is_empty() && !requires.is_empty()).then(|| InstalledNeed {
                module: module.to_owned(),
                requires: requires.to_owned(),
            })
        })
        .collect::<Option<Vec<_>>>()
        .map(InstalledNeeds::Declared)
}
