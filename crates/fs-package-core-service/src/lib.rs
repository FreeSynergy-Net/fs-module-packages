//! The package host as a module of the module host: one service on the module socket that serves the word `package.install`
//! (parameter `offer`) and installs an own-files package.
//!
//! Order of an install (fail closed, the first refusal ends it): the door client checks the stamp of the call and hands the handler
//! a `Verified`; the word is read as a typed command; the stamp must still be fit for a write; a job is started (one install of an
//! offer at a time); the offer is read from the source, judged by the five gates of `fs-package` over its `OfferView`, its bytes are
//! measured against the hash of the offer, the trusted keys are read FRESH and judged at the time of the clock port (`trusted_keys`:
//! purpose, revocation, valid window, fingerprint recomputed from the key bytes; a set that trusts nobody ends the install
//! `not-trusted`), the signature operator of the kind checks the bytes against those keys, and the staged bytes are placed by the
//! target.
//!
//! # The feature `dev-fakes` (OFF by default)
//!
//! The accept-all signature, the dev feed and the door handover file are the fakes of the dev start, the fixed trusted keys the one
//! of the rows. They exist ONLY with the feature `dev-fakes`: the types are not compiled without it (`signatures`, `dev_feed`, `door`,
//! `setup`, `trusted_keys_fixed`, `dev_trust`), so no other path leads to `AcceptAll`, `FixedTrustedKeys` or the generated test key; a set that trusts nobody never falls
//! back to them. A build without the feature has no signature port and REFUSES TO START: exit code 6 and a line on the error output,
//! never a fall back to a fake. A release build (`debug_assertions` off) with the feature does not compile (`compile_error!` below):
//! the simplest honest guard, because a release profile is exactly the build that must never carry a fake signature. (A check in the
//! release tool that the feature is never enabled is a card in `CHECKLIST.md`.) The rows that need the fakes run only with the
//! feature (`required-features`); the row `tests/default_build.rs` runs only without it and starts the real binary.
//!
//! # The wave that removes the copies
//!
//! One thing here is a copy until ONE wave: row 10, the move of the offer types into `fs-catalog-offers`. In it `OfferView` takes its
//! checked values (`Name`, `Release`, `Version`, `Target`, copies of the catalog's rules) from
//! `fs-catalog-offers`: one source. The cards are in `CHECKLIST.md`.
//!
//! FAKES, each named where it lives, and the row of the case runner says so:
//! 1. the door handover (`door`): the module host gives no key to a service yet;
//! 2. the offer source (`dev_feed`): a folder of files, no catalog, the hash measured from the file itself;
//! 3. the signature (`signatures`): the accept-all operator vouches for every byte;
//! 4. the store (`jobs`): in memory, gone with the process;
//! 5. the install target: own-files in a dev folder, no rpm, no root;
//! 6. the keeper of the installed record (`record_host`): an object host IN this process over an in-memory store, no socket, no door in
//!    front of it. The adapter itself (`host_records`) is real and takes any host; only this composition is the dev start's.
//! 7. the trusted keys of the rows (`trusted_keys_fixed`): a fixed list of trust records, judged like the records of the host. The dev
//!    start trusts a TEST key generated at every start (`dev_trust`), never the release key; no key bytes are in the repository.
//!
//! `module/` is the sample of the module folder (`module.toml`, `commands.toml` with the word) the module host finds next to the
//! program file `service`.
//!
//! Written with AI help (Claude Sonnet 5.5).
//!
//! Pattern: Facade – [`run`] puts the parts of the dev start together; every part is a port or a small object behind it.
#![deny(missing_docs)]
#![warn(clippy::pedantic)]

#[cfg(all(feature = "dev-fakes", not(debug_assertions)))]
compile_error!(
    "the feature `dev-fakes` carries an accept-all signature and must never be part of a release build"
);

pub mod answer;
#[cfg(feature = "dev-fakes")]
pub mod dev_feed;
#[cfg(feature = "dev-fakes")]
pub mod dev_trust;
#[cfg(feature = "dev-fakes")]
pub mod door;
pub mod handler;
pub mod host_records;
pub mod host_trust_reads;
pub mod installed_programs;
pub mod installer;
pub mod jobs;
#[cfg(unix)]
mod listen;
pub mod object_trusted_keys;
pub mod outcome;
pub mod own_files;
#[cfg(feature = "dev-fakes")]
pub mod plan_context_fake;
pub mod plan_files;
#[cfg(unix)]
pub mod plan_place;
pub mod plan_signer;
#[cfg(feature = "dev-fakes")]
pub mod plan_signer_fake;
pub mod plan_writer;
pub mod ports;
pub mod program_read;
pub mod record;
#[cfg(feature = "dev-fakes")]
pub mod record_host;
#[cfg(unix)]
mod run;
#[cfg(feature = "dev-fakes")]
#[cfg(unix)]
pub mod setup;
#[cfg(feature = "dev-fakes")]
pub mod signatures;
pub mod slots;
#[cfg(unix)]
pub mod trusted_file;
pub mod trusted_keys;
#[cfg(feature = "dev-fakes")]
pub mod trusted_keys_fixed;
pub mod word;

#[cfg(unix)]
pub use listen::{READ_DEADLINE, listen, serve_connection};
#[cfg(unix)]
pub use run::run;
