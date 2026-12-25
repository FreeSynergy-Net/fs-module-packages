//! The kit of the package kinds. TEST DOUBLES ONLY: the feature `kit` is for the `[dev-dependencies]` of a kind and nowhere else - a
//! normal or build dependency that turns it on would ship a privilege that always agrees and a signer that vouches for any bytes
//! (a row in `tests/kit_only_in_dev.rs` fails the build of the workspace when one does). What the kit gives: what every kind needs to test itself without starting a program or asking a person (feature `kit`).
//!
//! Pattern: Test Double - [`staged`] makes a stage entry for exactly the bytes of a test, [`Agreeing`] is a pretended privilege (the
//! person always agrees; what the pretended tool changes is the kind's closure) that records every elevated run as a [`Ran`], and
//! [`bench_folder`] makes a fresh folder below the test binary (inside the build's target folder, never below /tmp). The pretended
//! SYSTEM (what is installed, what a query answers) stays with the kind, because only the kind knows its tool. Ported from the local
//! fakes of the deb kind. Written with AI help (Claude Sonnet 5.5).

mod elevation;
mod folder;
mod staged;

pub use elevation::{Agreeing, Ran};
pub use folder::{Bench, bench_folder};
pub use staged::staged;
