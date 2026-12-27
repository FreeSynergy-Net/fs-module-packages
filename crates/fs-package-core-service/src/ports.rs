//! Pattern: Port – what the installer needs from outside, nothing more: where an offer and its bytes come from, and where a package goes.

use fs_core_os::RepoId;
use fs_kernel_signing::Staged;
use fs_package::OfferView;
use fs_package::view::{Name, Release};

/// Where offers and the bytes behind them come from. The real source is the catalog module (a stamped read module to module); today
/// only the dev feed (`DevFeed`) exists, a FAKE.
pub trait OfferSource: Send + Sync {
    /// The repository the offers of this source come from; it reaches the install plan the door signs.
    fn repository(&self) -> RepoId;

    /// The offer of this name, as the gates read it; `None` when the source knows no such offer.
    fn offer(&self, name: &str) -> Option<OfferView>;

    /// The bytes of the file of `version` of package `name` for the machine; `None` when the source holds none.
    fn bytes(&self, name: &Name, version: &Release) -> Option<Vec<u8>>;
}

/// Where a checked package goes. The first real one is own-files (a folder of the person); rpm and deb come later.
pub trait InstallTarget: Send + Sync {
    /// Puts the staged bytes in place as `name` at `version`.
    ///
    /// # Errors
    /// The refusal of the system, as its code and its detail.
    fn place(&self, name: &str, version: &str, staged: &Staged) -> Result<(), PlaceRefused>;
}

/// The system said no.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaceRefused {
    /// The code of the refusal kind, as the system spells it.
    pub code: &'static str,
    /// The detail, for people.
    pub detail: String,
}
