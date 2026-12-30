//! Pattern: Strategy in a Registry – one [`Gate`] object per reason to refuse an offer of the software catalog.
//! Deviation: not a Chain of Responsibility; no gate stops the others, a fold ([`Gates::judge`]) asks all of them.
//!
//! The one responsibility of this crate (module `packages`): what is installed here and what may be installed.
//! This part answers "may it be installed" and brings the file to the system's door. Deliberately NOT here: the catalog
//! itself (the gates read an [`OfferView`], never an offer), network, signature algorithms, trust of the catalog file, release channels, texts,
//! package formats, system programs, rights.
//!
//! # The chain from a catalog entry to the system
//!
//! Each link takes what the one before it made, by value, so none can be left out or used twice.
//!
//! 0. [`Closure::resolve`] collects the asked offer and every offer it `requires`, transitively (cycles are one group, the whole
//!    closure is ONE install), and [`Closure::judge`] asks step 1 about every member; one refused member refuses them all.
//! 1. [`Gates::judge`] makes an [`Admitted`]: package, version and the one file chosen for this machine. Nothing
//!    else makes one. It says "a check is possible", NOT "the file is good". It cannot be copied and borrows the offer;
//!    [`Checked`] owns what it needs, so the offer can be read again while the bytes wait.
//! 2. [`Downloader::download`] takes the [`Admitted`] (never an address from elsewhere): the file from a mirror that
//!    is offered (live), bounded by the size the catalog names, and the detached signature, into a private file.
//! 3. [`Downloaded::check`]: the file is read once and those bytes are measured against the digest of the offer; then the
//!    signature operator of the artifact's kind ([`SignatureCheck`]) checks THOSE bytes against the [`ReleaseKeys`] at the
//!    caller's time. [`Checked`] holds them with the signer.
//! 4. [`Checked::confirm`] judges the offer of the catalog as it is NOW once more and only then puts the bytes on the
//!    [`Shelf`] (the module's stage). [`Ready`] names what the command names; dropping it withdraws the bytes.
//! 5. The command (`package.install`, `package.update`: record = package, `version`, `digest`) is made from a
//!    [`Ready`] by `fs-package-service`. It carries no bytes and no proof; the OS object takes both from the stage and
//!    measures the bytes again.

mod admitted;
mod check;
pub mod closure;
mod download;
mod fetch;
mod floor;
mod gate;
mod gates;
mod kinds;
mod ready;
mod refusal;
mod release_keys;
pub mod rules;
mod ruling;
mod shelf;
mod signature;
pub mod view;

pub use admitted::Admitted;
pub use check::Checked;
pub use closure::{Closure, ClosureRefusal, MAX_MEMBERS};
pub use download::{DownloadLimits, Downloaded, Downloader};
pub use fetch::{Fetch, FetchError, Watch};
pub use floor::{Floor, ReleaseOrder};
pub use gate::{Candidate, Gate, Machine, Subject};
pub use gates::{FOLD, Gates};
pub use kinds::Kinds;
pub use ready::Ready;
pub use refusal::{Refusal, Refusals};
pub use release_keys::{KeyRefusal, OPENPGP, ReleaseKey, ReleaseKeys};
pub use ruling::{Reason, Ruling};
pub use shelf::{Held, Shelf, ShelfLimits};
pub use signature::{PURPOSE, SignatureCheck, SignatureChecks, SignatureTrust};
pub use view::{OfferView, ViewError};

/// Why a step of the flow did not happen: the one [`Reason`] the gates use too.
pub type Stop = Reason;
