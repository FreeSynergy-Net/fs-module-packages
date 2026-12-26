//! The rows of the sync: stale syncs change nothing, jobs and syncs never overlap, and the pages.
//!
//! Pattern: Conformance suite (as [`rows_install`](super::rows_install)).
use super::host::Fate;
use super::host_model::HostMutant;
use super::rows_install::fresh;
use super::subject::Subject;
use super::world::{World, names, parent};
use crate::{
    Actor, Answer, CallContext, Generation, Reason, Reconciled, SyncEntry, SyncPage,
    TableGeneration, Word, WorkflowHost,
};

/// A sync with a lower table generation, or an entry lower than the generation held, changes nothing; every word of a job and of
/// a sync is asked under the ONE lock, and each sync carries a higher table generation.
#[must_use]
pub fn stale_sync_and_one_lock(subject: &dyn Subject, host: HostMutant) -> Vec<&'static str> {
    let world = fresh(host);
    let clock = world.offer("net.freesynergy.clock", &["clock"]);
    let _ = subject.install(&world, &clock, parent(Actor::Person));
    let _ = subject.reconcile(&world);
    let _ = subject.reconcile(&world);
    let mut broken = Vec::new();
    let tables: Vec<TableGeneration> = world
        .log
        .asked()
        .iter()
        .filter_map(|asked| asked.table)
        .collect();
    if tables.len() != 2 || tables[0] >= tables[1] {
        broken.push("every sync carries a higher table generation");
    }
    if world.log.asked().iter().any(|asked| !asked.lock_held) {
        broken.push("every word of a job and of a sync is asked under the one lock");
    }
    let late = SyncPage {
        table_generation: TableGeneration::NONE,
        page: 1,
        pages: 1,
        packages: Vec::new(),
    };
    let answer = world.host.sync(&CallContext::ModuleSeat, &late);
    if answer != Answer::Refused(Reason::Stale) || world.active(&clock) != names(&["clock"]) {
        broken.push("a sync lower than the one applied is refused and changes nothing");
    }
    let lower = world
        .store
        .installed_of(&clock)
        .and_then(|record| record.programs)
        .map(|programs| SyncEntry {
            generation: Generation::NONE,
            programs,
        });
    let active = |world: &World| {
        world
            .host
            .model()
            .owners
            .get(&clock.to_string())
            .and_then(|lists| lists.active.clone())
    };
    let before = active(&world);
    let newest = TableGeneration::stored(u64::MAX);
    let page = SyncPage {
        table_generation: newest,
        page: 1,
        pages: 1,
        packages: lower.into_iter().collect(),
    };
    let _ = world.host.sync(&CallContext::ModuleSeat, &page);
    if active(&world) != before {
        broken.push("an entry lower than the generation held changes nothing");
    }
    broken
}

/// A world with `count` installed packages of one program each.
fn many(count: usize, host: HostMutant) -> World {
    let world = fresh(host);
    for at in 0..count {
        let package = format!("net.freesynergy.p{at:02}");
        let program = format!("p{at:02}");
        let owner = world.offer(&package, &[program.as_str()]);
        let _ = Subject::install(&super::subject::Real, &world, &owner, parent(Actor::Person));
    }
    world
}

/// A table of 40 packages goes in 3 pages, in order; a page that fails stops the rest; the same table gives the same pages.
#[must_use]
pub fn pages_in_order(subject: &dyn Subject, host: HostMutant) -> Vec<&'static str> {
    let mut broken = Vec::new();
    let world = many(40, host);
    let sent = subject.reconcile(&world);
    let pages: Vec<(u32, u32)> = world
        .log
        .asked()
        .iter()
        .filter_map(|asked| asked.page)
        .collect();
    if pages != [(1, 3), (2, 3), (3, 3)]
        || !matches!(
            sent,
            Ok(Reconciled::Sent {
                answer: Answer::Accepted,
                ..
            })
        )
    {
        broken.push("a table of 40 packages goes in 3 pages, in order");
    }
    let world = many(40, host);
    world
        .host
        .plan(Word::Sync, &[Fate::Answered, Fate::Refused(Reason::Bound)]);
    let _ = subject.reconcile(&world);
    let syncs = world
        .log
        .asked()
        .iter()
        .filter(|asked| asked.word == Word::Sync)
        .count();
    if syncs != 2 {
        broken.push("a page that fails stops the rest of the sync");
    }
    let table = crate::table(world.store.as_ref());
    let first = table
        .as_ref()
        .ok()
        .map(|table| crate::pages(table, &world.bounds));
    let second = table
        .as_ref()
        .ok()
        .map(|table| crate::pages(table, &world.bounds));
    if first.is_none() || first != second {
        broken.push("the same table gives the same pages");
    }
    broken
}
