//! Pattern: Port – what the installer needs from outside, nothing more: where an offer, its bytes and its signature come from, which
//! signature checks and keys count, what time it is, and where a package goes.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use fs_core_os::Staged;
use fs_package::view::{Name, Release};
use fs_package::{OfferView, SignatureChecks};

use crate::trusted_keys::{TrustScope, TrustedKeys};

/// Where offers and the bytes behind them come from. The real source is the catalog module (a stamped read module to module); today
/// only the dev feed (`DevFeed`) exists, a FAKE.
pub trait OfferSource: Send + Sync {
    /// The offer of this name, as the gates read it; `None` when the source knows no such offer.
    fn offer(&self, name: &str) -> Option<OfferView>;

    /// The bytes of the file of `version` of package `name` for the machine; `None` when the source holds none.
    fn bytes(&self, name: &Name, version: &Release) -> Option<Vec<u8>>;

    /// The detached signature of that file; `None` when the source holds none (the check then says `signature-missing`).
    fn signature(&self, name: &Name, version: &Release) -> Option<Vec<u8>>;
}

/// The time of a signature check: unix seconds. The operator reads no clock; the installer asks this port once per install.
pub trait Clock: Send + Sync {
    /// Now, in unix seconds.
    fn unix_seconds(&self) -> u64;
}

/// The clock of the system.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn unix_seconds(&self) -> u64 {
        // A clock before 1970 is a broken clock: time 0 makes every signature "from the future", so the check refuses.
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs())
    }
}

/// What the signature of an install is checked with: the operators of the kinds (the same registry the gates were built with), where
/// the trusted release keys come from (asked fresh for every install), and the clock.
pub struct Signatures {
    /// The operators of the signature kinds.
    pub checks: Arc<SignatureChecks>,
    /// The trusted release keys, read and judged for every install.
    pub keys: Box<dyn TrustedKeys>,
    /// The time of each check.
    pub clock: Box<dyn Clock>,
}

/// Where a checked package goes. The first real one is own-files (a folder of the person); rpm and deb come later.
pub trait InstallTarget: Send + Sync {
    /// For which scope this target installs: the person's own folder, or the machine (the trusted keys are asked for it).
    fn scope(&self) -> TrustScope;

    /// Puts the staged bytes in place as `name` at `version`.
    ///
    /// # Errors
    /// The refusal of the system, as its code and its detail.
    fn place(&self, name: &str, version: &str, staged: &Staged) -> Result<(), PlaceRefused>;

    /// The folder the files of the package `name` were placed in (where its installed program file lies); `None` for a target that does not
    /// know it (the record then names `program-missing`).
    fn program_folder(&self, _name: &str) -> Option<std::path::PathBuf> {
        None
    }
}

/// The system said no.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaceRefused {
    /// The code of the refusal kind, as the system spells it.
    pub code: &'static str,
    /// The detail, for people.
    pub detail: String,
}
