//! Pattern: Strategy – the gate objects, one per file. [`Gates::standard`](crate::Gates::standard) puts them
//! together.

mod cell_matches_offer;
mod coming_soon;
mod needs_store;
mod no_downgrade;
mod no_file;
mod not_supported;
mod unsigned;

use fs_kernel_catalogs::software::Offer;

pub use cell_matches_offer::CellMatchesOffer;
pub use coming_soon::ComingSoon;
pub use needs_store::NeedsStore;
pub use no_downgrade::NoDowngrade;
pub use no_file::NoFileForThisMachine;
pub use not_supported::NotSupported;
pub use unsigned::Unsigned;

/// The kind of an offer: `fs:kind`, and a program when the entry names none.
fn kind_of(offer: &Offer) -> &str {
    offer
        .properties
        .get("fs:kind")
        .map_or("program", String::as_str)
}
