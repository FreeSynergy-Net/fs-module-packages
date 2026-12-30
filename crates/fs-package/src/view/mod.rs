//! Pattern: Value object (read model) – `OfferView`, what the gates read of one offer of the software catalog, and
//! nothing else. Plain values without the catalog crate: whoever owns an offer (the catalog of the old kernel today,
//! the catalog module later) builds this view from it; the gates never see the offer itself.
//!
//! Deviation: the fields are public so a test can break one fact at a time; every constructor checks its input (bounded,
//! no control characters), and the checks are the only way in from outside.
//!
//! The facts, and the gate that reads each one:
//!
//! 1. `name`, `kind`, `min_store`: `coming-soon`, `not-supported`, `needs-store`.
//! 2. `releases` (newest first, as the reader of the catalog guarantees): the choice of the file.
//! 3. `requires`: the closure (`crate::Closure`), which judges every required offer with the same gates.
//! 4. per file: package, version and target (`cell-matches-offer`, `no-file-for-this-machine`), the signature
//!    (`unsigned`), the digest, the size and the live mirrors (the download).

mod error;
mod file;
mod names;
mod offer;

pub use error::ViewError;
pub use file::{FileView, MirrorState, MirrorView, SignatureView};
pub use names::{Name, Release, Target, Version};
pub use offer::{
    MAX_ADDRESS, MAX_FILES, MAX_MIRRORS, MAX_RELEASES, MAX_REQUIREMENTS, MAX_TEXT, OfferView,
    ReleaseView,
};
