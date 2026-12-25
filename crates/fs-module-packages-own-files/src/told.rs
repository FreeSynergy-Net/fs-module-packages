//! Pattern: Adapter - the refusals of the lower layers (a disk error, a refused archive) as the one refusal of the contract.
//! Written with AI help (Claude Sonnet 5.5).

use std::io;

use fs_format_targz::Refusal as Archive;
use fs_module_packages_system::OsRefusal;

/// A disk error as a refusal. A cancel (`Interrupted`) is told apart from a failure.
pub(crate) fn from_io(e: &io::Error) -> OsRefusal {
    if e.kind() == io::ErrorKind::Interrupted {
        OsRefusal::cancelled()
    } else {
        OsRefusal::failed(&e.to_string())
    }
}

/// A refused archive as a refusal: a withdrawn offer is a cancel, every other word of the reader is a failure with that word.
pub(crate) fn from_archive(e: &Archive) -> OsRefusal {
    match e {
        Archive::Cancelled => OsRefusal::cancelled(),
        other => OsRefusal::failed(&other.to_string()),
    }
}

/// The look whether the offer was taken back.
pub(crate) fn stopped(stop: &dyn Fn() -> bool) -> Result<(), OsRefusal> {
    if stop() {
        Err(OsRefusal::cancelled())
    } else {
        Ok(())
    }
}
