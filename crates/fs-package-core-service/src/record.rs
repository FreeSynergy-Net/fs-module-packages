//! Pattern: Port – what the service needs from outside to keep the installed record: one call, made with the stamp of the person who asked.
//!
//! The record is written AS the person who asked: the port gets the verified call itself, so the host that keeps the record sees the
//! caller's stamp and no other. The service owns no identity that writes (a machine writer does not exist yet: the host refuses every
//! actor that is not a person or a run of one), so nothing in this port names a writer of its own.

use fs_door_client::Verified;

use crate::program_read::ProgramFact;

/// The kind of the record: the sheet's kind `package-owner`, which the object host serves under the name of its object, `PackageOwner`.
pub const KIND: &str = "PackageOwner";

/// The kind of package the own-files target installs, as the sheet's `kind` choice spells it.
pub const PACKAGE_KIND: &str = "own-files";

/// What an install did, as far as the record keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstalledFacts<'a> {
    /// What the installed program file of the package says (frontends, module needs, digest of the file), or the word why not.
    pub program: &'a ProgramFact,
    /// The package name (the title of the record).
    pub package: &'a str,
    /// The version that was placed.
    pub version: &'a str,
    /// The digest of the placed bytes, as the offer names it.
    pub digest: &'a str,
}

/// The record could not be written: the code word of the keeper.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordRefused {
    /// The code of the refusal as the keeper spells it (a closed word, never a sentence); the service puts it in the detail of its own refusal.
    pub code: String,
}

/// Where the installed record of a package is kept.
pub trait RecordPort: Send + Sync {
    /// Writes (or renews) the record of the package of `facts` as the person of `call`: `installed` set, the version of the facts, the
    /// generation one higher than the last record of the package (the first is 1).
    ///
    /// # Errors
    /// [`RecordRefused`] when the keeper declines or cannot be reached; nothing is changed then.
    fn installed(&self, call: &Verified, facts: &InstalledFacts<'_>) -> Result<(), RecordRefused>;
}
