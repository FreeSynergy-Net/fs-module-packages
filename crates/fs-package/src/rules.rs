//! Pattern: Strategy – the five gate objects, one per file, and the registry that holds them.

mod coming_soon;
mod needs_store;
mod no_file;
mod not_supported;
mod unsigned;

use std::collections::BTreeSet;
use std::sync::Arc;

use fs_kernel_catalogs::registry::{Refused, Registry};
use fs_kernel_catalogs::software::Offer;
use fs_kernel_signing::Verifier;

pub use coming_soon::ComingSoon;
pub use needs_store::NeedsStore;
pub use no_file::NoFileForThisMachine;
pub use not_supported::NotSupported;
pub use unsigned::Unsigned;

use crate::{Gate, KindHandler};

/// The kind of an offer: `fs:kind`, and a program when the entry names none.
fn kind_of(offer: &Offer) -> &str {
    offer
        .properties
        .get("fs:kind")
        .map_or("program", String::as_str)
}

/// The five gates in a registry. `announced` are the kinds that are listed as "coming soon", `kinds` the kinds this
/// module installs, `verifiers` the signature checks that exist (the same registry the download is checked with).
///
/// # Errors
/// [`Refused`] when two gates have one key (a mistake in this crate).
pub fn standard(
    announced: BTreeSet<String>,
    kinds: Arc<Registry<dyn KindHandler>>,
    verifiers: Arc<Registry<dyn Verifier>>,
) -> Result<Registry<dyn Gate>, Refused> {
    let announced = Arc::new(announced);
    let mut gates: Registry<dyn Gate> = Registry::new();
    gates
        .register(Box::new(ComingSoon::new(announced.clone(), kinds.clone())))?
        .register(Box::new(NotSupported::new(announced, kinds)))?
        .register(Box::new(NeedsStore))?
        .register(Box::new(Unsigned::new(verifiers)))?
        .register(Box::new(NoFileForThisMachine))?;
    Ok(gates)
}
