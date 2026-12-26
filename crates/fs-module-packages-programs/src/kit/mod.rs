//! The kit of the programs push. TEST DOUBLES ONLY: the feature `kit` is for the `[dev-dependencies]` and the rows of this crate;
//! nothing here is a real port.
//!
//! Pattern: Test Double and Conformance suite - a pretended world ([`World`]: a clock that moves only when moved, counting keys, a
//! store in memory, a system with a verified declaration and a package folder, a workflow host modelled on its rules with planned
//! fates per call, all on one timeline), the subject under test ([`Subject`]: the real processes by default), the mutants (one
//! switch per broken rule: [`Mutant`] on the package host side, [`HostMutant`] on the modelled host) and the rows (each returns
//! the broken rules as words; empty means the subject keeps the contract). Written with AI help (Claude Opus 5.5).

mod clock;
mod host;
mod host_lists;
mod host_model;
mod keys;
mod log;
mod mutant_health;
mod mutant_hello;
mod mutant_paths;
mod mutant_ports;
mod mutants;
mod pause;
mod rows_busy;
mod rows_health;
mod rows_install;
mod rows_removal;
mod rows_replay;
mod rows_sync;
mod store;
mod subject;
mod system;
mod world;

pub use clock::StepClock;
pub use host::{FakeWorkflowHost, Fate};
pub use host_model::{HostMutant, Lists, Model};
pub use keys::CountingKeys;
pub use log::{Asked, Event, Log};
pub use mutant_ports::{HostSwitch, KeepingSystem, MutantHost};
pub use mutants::Mutant;
pub use pause::{GateClock, PAUSE_BOUND, PausingSystem};
pub use rows_busy::{
    clock_back_does_not_block, hello_during_a_job, over_the_capacity, two_hellos_at_once,
};
pub use rows_health::{
    deferred_outcome_shown, fault_is_shown, later_sync_overwrites, used_up_is_shown,
};
pub use rows_install::{
    fresh, install_in_order, nothing_ran, refusal_rolls_back, retry_keeps_the_key, undo_accepted,
    withdraw_pending,
};
pub use rows_removal::{
    catalog_has_every_word, no_programs_no_call, origin_stays_marked, seat_refusal_is_definite,
    word_before_files,
};
pub use rows_replay::{
    install_drains_first, install_supersedes, old_attempts_lose, sync_removes_the_rest,
};
pub use rows_sync::{late_sync_refused, pages_in_order, stale_sync_and_one_lock};
pub use store::{Held, MemoryStore};
pub use subject::{Real, Subject};
pub use system::{FakeSystem, FolderSystem};
pub use world::{VerifiedFake, World, kind, names, owner, parent, programs};
