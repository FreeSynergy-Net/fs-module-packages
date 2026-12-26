//! One pretended world for a row: the ports wired to one timeline, and the subject under test.
//!
//! Pattern: Test Double (fixture) - the pretended ports of one row on one timeline, and the names a row uses.
use std::sync::Arc;

use fs_core_value::{CheckedName, ProgramName};
use fs_module_packages_system::PackageName;

use super::clock::StepClock;
use super::host::FakeWorkflowHost;
use super::keys::CountingKeys;
use super::log::{Event, Log};
use super::store::MemoryStore;
use super::system::FakeSystem;
use crate::{Actor, Bounds, Change, Owner, PackageKind, ParentCall, Ports, VerifiedCall, Word};

/// The ports of one row.
pub struct World {
    /// The timeline.
    pub log: Log,
    /// The clock.
    pub clock: Arc<StepClock>,
    /// The keys.
    pub keys: CountingKeys,
    /// The store.
    pub store: Arc<MemoryStore>,
    /// The system.
    pub system: FakeSystem,
    /// The workflow host.
    pub host: FakeWorkflowHost,
    /// The bounds (the defaults).
    pub bounds: Bounds,
}

impl Default for World {
    fn default() -> Self {
        let log = Log::default();
        let clock = Arc::new(StepClock::default());
        let store = Arc::new(MemoryStore::new(log.clone()));
        let bounds = Bounds::default();
        Self {
            host: FakeWorkflowHost::new(
                Arc::clone(&clock),
                bounds.call(),
                Arc::clone(&store),
                log.clone(),
            ),
            system: FakeSystem::new(log.clone()),
            keys: CountingKeys::default(),
            log,
            clock,
            store,
            bounds,
        }
    }
}

impl World {
    /// The ports of this world.
    #[must_use]
    pub fn ports(&self) -> Ports<'_> {
        Ports {
            host: &self.host,
            store: self.store.as_ref(),
            system: &self.system,
            keys: &self.keys,
            clock: self.clock.as_ref(),
            bounds: self.bounds,
        }
    }

    /// The system offers `package` (of the first kind of the family table) declaring `names`; its package folder carries one more.
    #[must_use]
    pub fn offer(&self, package: &str, names: &[&str]) -> Owner {
        let owner = owner(package);
        let mut folder = programs(names);
        folder.extend(programs(&["from-folder"]));
        self.system.offer(&owner, programs(names), folder);
        owner
    }

    /// The place on the timeline of the first store write with a change that `pick` picks.
    #[must_use]
    pub fn wrote_at(&self, pick: &dyn Fn(&Change) -> bool) -> Option<usize> {
        self.log
            .first(&|event| matches!(event, Event::Wrote(changes) if changes.iter().any(pick)))
    }

    /// The places on the timeline of every store write with a change that `pick` picks.
    #[must_use]
    pub fn wrote_all(&self, pick: &dyn Fn(&Change) -> bool) -> Vec<usize> {
        let events = self.log.events();
        let picked = events.iter().enumerate().filter(
            |(_, event)| matches!(event, Event::Wrote(changes) if changes.iter().any(pick)),
        );
        picked.map(|(at, _)| at).collect()
    }

    /// The place on the timeline of the first call of `word`.
    #[must_use]
    pub fn asked_at(&self, word: Word) -> Option<usize> {
        self.log
            .first(&|event| matches!(event, Event::Asked(asked) if asked.word == word))
    }

    /// The active programs of `owner` at the workflow host.
    #[must_use]
    pub fn active(&self, owner: &Owner) -> Option<Vec<String>> {
        self.host.model().active(&owner.to_string())
    }
}

/// The kind at place `at` of the family table (the rows name kinds only through it).
///
/// # Panics
/// When the table is shorter.
#[must_use]
pub fn kind(at: usize) -> PackageKind {
    PackageKind::family_table()
        .nth(at)
        .expect("a kind of the family table")
        .1
}

/// The owner `package` of the first kind of the family table.
///
/// # Panics
/// When `package` is no package name.
#[must_use]
pub fn owner(package: &str) -> Owner {
    Owner::new(kind(0), PackageName::new(package).expect("a package name"))
}

/// The programs `names`.
///
/// # Panics
/// When a name is no program name.
#[must_use]
pub fn programs(names: &[&str]) -> Vec<ProgramName> {
    names
        .iter()
        .map(|name| ProgramName::parse(name).expect("a program name"))
        .collect()
}

/// The names as the host keeps them.
#[must_use]
pub fn names(names: &[&str]) -> Option<Vec<String>> {
    Some(names.iter().map(|name| (*name).to_owned()).collect())
}

/// A pretended call the door verified (the adapter's real one is the door's verified call).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedFake {
    /// The identity of the call.
    pub call: String,
    /// Who made it.
    pub actor: Actor,
}

impl crate::context::Sealed for VerifiedFake {}

impl VerifiedCall for VerifiedFake {
    fn call(&self) -> String {
        self.call.clone()
    }

    fn actor(&self) -> Actor {
        self.actor
    }
}

/// The call of a job of `actor`, as if the door verified it.
#[must_use]
pub fn parent(actor: Actor) -> ParentCall {
    ParentCall::of(&VerifiedFake {
        call: "call-1".to_owned(),
        actor,
    })
}
