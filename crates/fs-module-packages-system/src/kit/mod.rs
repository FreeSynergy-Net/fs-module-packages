//! The kit of the package kinds. TEST DOUBLES ONLY: the feature `kit` is for the `[dev-dependencies]` of a kind and nowhere else - a
//! normal or build dependency that turns it on would ship a privilege that always agrees and a signer that vouches for any bytes
//! (a row in `tests/kit_only_in_dev.rs` fails the build of the workspace when one does). What the kit gives: what every kind needs to test itself without starting a program or asking a person (feature `kit`).
//!
//! Pattern: Test Double - [`staged`] makes a stage entry for exactly the bytes of a test, [`Agreeing`] is a pretended privilege (the
//! person always agrees; what the pretended tool changes is the kind's closure) that records every elevated run as a [`Ran`], and
//! [`bench_folder`] makes a fresh folder below the test binary (inside the build's target folder, never below /tmp). The pretended
//! SYSTEM (what is installed, what a query answers) stays with the kind, because only the kind knows its tool; the rows a kind runs
//! over it are [`check_prepared_drop`] (K14) and [`check_switching_defaults`] (K15), and [`FakePackageSystem`] is the plain system
//! that overrides nothing. Ported from the local fakes of the deb kind and the kit of fs-kernel-os 0.10.0. Written with AI help
//! (Claude Sonnet 5.5, Claude Opus 5.5).

mod elevation;
mod fake_package;
mod folder;
mod rows;
mod staged;

pub use elevation::{Agreeing, Ran};
pub use fake_package::FakePackageSystem;
pub use folder::{Bench, bench_folder};
pub use rows::{check_prepared_drop, check_switching_defaults};
pub use staged::staged;
