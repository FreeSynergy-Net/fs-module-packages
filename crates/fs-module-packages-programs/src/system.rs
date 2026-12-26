//! The system install of a package as the programs push needs it.
//!
//! Pattern: Port (the package kinds and the signature check are the package host's; this crate only orders the push around them).
//! The programs come out of `install` ONLY from the VERIFIED declaration of the package, after the system install and the check.
use crate::{Owner, ProgramsCall};

/// Why the system install or removal failed (the text of the kind, shown to the person).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemFault(pub String);

/// The system side of an install.
pub trait SystemInstall {
    /// Install the files of `owner` and check its signature. The programs returned come ONLY from the VERIFIED declaration of the
    /// package, read after the signature check succeeded (never from a file of the package folder); `None` when it owns no program.
    ///
    /// # Errors
    /// The install or the check failed; nothing of the package stays.
    fn install(&self, owner: &Owner) -> Result<Option<ProgramsCall>, SystemFault>;

    /// Remove the files of `owner`.
    ///
    /// # Errors
    /// The removal failed.
    fn remove(&self, owner: &Owner) -> Result<(), SystemFault>;
}
