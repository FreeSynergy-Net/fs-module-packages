//! Is there anything newer to update to? The row of an installed package shows Update only when its source offers a newer release.
//!
//! Pattern: Tolerant Reader - what cannot be decided keeps the button; the door and the update check still refuse with their reason.

use fs_kernel_catalogs::software::{OfferRef, Offers, Release};
use fs_package::{Floor, Ruling};

use crate::actions::offer;
use crate::order;
use crate::records::Installed;

/// Is a newer release of this package offered by the source it came from? Anything that cannot be decided (no offer read, no
/// order, a version that is not ordered) keeps the button: the door and the update check refuse with their reason anyway.
pub(crate) async fn update_still_useful(
    offers: &dyn Offers,
    record: &Installed,
    has: &str,
) -> bool {
    let asked = OfferRef::from_source(record.source.clone(), record.name.clone());
    let Ok(found) = offer(offers, &asked).await else {
        return true;
    };
    let (Some(by), Some(has)) = (order::named(found.order()), Release::new(has)) else {
        return true;
    };
    found
        .offer()
        .releases
        .first()
        .is_none_or(|top| !matches!(Floor::new(has, by).rule(&top.version), Ruling::Refuse(_)))
}
