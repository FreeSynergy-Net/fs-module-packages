//! Pattern: Port - where the current offer of a package comes from: the module catalog, never a copy of its data.

use fs_interfaces::module::Refusal;
use fs_kernel_catalogs::software::{Offer, PackageName};

/// Pattern: Port - the offer of one package as the catalog says it at the moment of the call. Blocking.
pub trait Offers: Send + Sync {
    /// The offer, read again at every call (the flow judges it a second time right before the command).
    ///
    /// # Errors
    /// The refusal says why there is no offer.
    fn offer(&self, name: &PackageName) -> Result<Offer, Refusal>;
}

/// Pattern: Null Object - no way to the module catalog. The rows of that module carry no file (hash, size, signature,
/// mirror) and the kit hands a module no read link to another one: so nothing can be installed, and it says so.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoCatalog;

impl Offers for NoCatalog {
    fn offer(&self, _: &PackageName) -> Result<Offer, Refusal> {
        Err(Refusal::of(
            "unsupported",
            501,
            "catalog-offer-unreachable: the module catalog does not serve the files of an entry yet",
        ))
    }
}
