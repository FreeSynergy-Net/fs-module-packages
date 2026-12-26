//! The rules of the workflow host as the package host relies on them, as a small model.
//!
//! Pattern: Test Double (model) - staged and active list per owner, the highest generation applied (kept after a removal as a
//! tombstone), one owner per program (a staged list counts as held), a commit only of the staged attempt, a full sync with a table
//! generation. The host-side mutants are switches of the model, so a row can show that it depends on the rule.
use std::collections::BTreeMap;

pub use super::host_lists::{HostMutant, Lists};
use crate::{Answer, Attempt, Generation, Reason, SyncEntry, SyncPage, TableGeneration};

/// The state of the pretended workflow host.
#[derive(Debug, Default)]
pub struct Model {
    /// The lists per owner (its text).
    pub owners: BTreeMap<String, Lists>,
    /// The highest table generation applied by a sync.
    pub table: TableGeneration,
    /// The highest table generation seen from ANY word.
    pub seen: TableGeneration,
    /// Every (owner, generation) that was ever active: a flow could have run for it.
    pub ever_active: Vec<(String, Generation)>,
    /// The staged pages of the sync of one table generation, by page.
    pub pages: Option<(TableGeneration, BTreeMap<u32, Vec<SyncEntry>>)>,
    /// The host-side mutant.
    pub mutant: HostMutant,
}

impl Model {
    fn stale(&self, owner: &str, generation: Generation) -> bool {
        let held = self
            .owners
            .get(owner)
            .map_or(Generation::NONE, |lists| lists.held);
        self.mutant != HostMutant::NoGenerationCompare && generation < held
    }

    fn owned_elsewhere(&self, owner: &str, programs: &[String]) -> bool {
        self.owners
            .iter()
            .filter(|(other, _)| other.as_str() != owner)
            .any(|(_, lists)| {
                let staged = lists.staged.iter().flat_map(|(_, _, names)| names);
                let active = lists.active.iter().flat_map(|(_, names)| names);
                staged.chain(active).any(|name| programs.contains(name))
            })
    }

    fn activate(&mut self, owner: &str, generation: Generation, programs: Vec<String>) {
        let lists = self.owners.entry(owner.to_owned()).or_default();
        lists.active = Some((generation, programs));
        lists.held = lists.held.max(generation);
        self.ever_active.push((owner.to_owned(), generation));
    }

    fn see(&mut self, table: TableGeneration) {
        self.seen = self.seen.max(table);
    }

    /// `workflow.install`: stage.
    pub fn stage(&mut self, owner: &str, attempt: Attempt, programs: Vec<String>) -> Answer {
        self.see(attempt.table_generation);
        if self.stale(owner, attempt.generation) {
            return Answer::Refused(Reason::Stale);
        }
        if self.owned_elsewhere(owner, &programs) {
            return Answer::Refused(Reason::Owned);
        }
        let lists = self.owners.entry(owner.to_owned()).or_default();
        lists.staged = Some((attempt.generation, attempt.key, programs));
        lists.held = lists.held.max(attempt.generation);
        Answer::Accepted
    }

    /// `workflow.commit`: the staged attempt becomes active.
    pub fn commit(&mut self, owner: &str, attempt: Attempt) -> Answer {
        self.see(attempt.table_generation);
        if self.stale(owner, attempt.generation) {
            return Answer::Refused(Reason::Stale);
        }
        let lists = self.owners.entry(owner.to_owned()).or_default();
        if lists
            .active
            .as_ref()
            .is_some_and(|(generation, _)| *generation == attempt.generation)
        {
            return Answer::Accepted;
        }
        match lists.staged.take() {
            Some((generation, key, programs))
                if generation == attempt.generation && key == attempt.key =>
            {
                self.activate(owner, generation, programs);
                Answer::Accepted
            }
            other => {
                lists.staged = other;
                Answer::Refused(Reason::UnknownStage)
            }
        }
    }

    /// `workflow.uninstall`: both lists go, the generation stays as a tombstone.
    pub fn uninstall(
        &mut self,
        owner: &str,
        generation: Generation,
        table: TableGeneration,
    ) -> Answer {
        self.see(table);
        if self.stale(owner, generation) {
            return Answer::Refused(Reason::Stale);
        }
        let lists = self.owners.entry(owner.to_owned()).or_default();
        lists.staged = None;
        lists.active = None;
        lists.held = lists.held.max(generation);
        Answer::Accepted
    }

    /// `workflow.sync`: one page; the pages of one table generation are staged, the last one applies them all at once.
    pub fn sync(&mut self, page: &SyncPage) -> Answer {
        let floor = match self.mutant {
            HostMutant::NoTableCompare => TableGeneration::NONE,
            HostMutant::CompareOnlyApplied => self.table,
            _ => self.table.max(self.seen),
        };
        if page.table_generation < floor {
            return Answer::Refused(Reason::Stale);
        }
        self.see(page.table_generation);
        let staged = match &mut self.pages {
            Some((table, staged)) if *table == page.table_generation => staged,
            _ => {
                &mut self
                    .pages
                    .insert((page.table_generation, BTreeMap::new()))
                    .1
            }
        };
        staged.insert(page.page, page.packages.clone());
        let complete = (1..=page.pages).all(|at| staged.contains_key(&at));
        if complete {
            let entries: Vec<SyncEntry> = staged.values().flatten().cloned().collect();
            self.pages = None;
            self.apply(page.table_generation, &entries);
        }
        Answer::Accepted
    }

    /// The whole table: the full set; an entry lower than the generation held is left as it is.
    fn apply(&mut self, table: TableGeneration, packages: &[SyncEntry]) {
        self.table = self.table.max(table);
        let named: Vec<String> = packages
            .iter()
            .map(|entry| entry.programs.owner().to_string())
            .collect();
        if self.mutant != HostMutant::SyncOnlyAdds {
            for (owner, lists) in &mut self.owners {
                if !named.contains(owner) {
                    lists.staged = None;
                    lists.active = None;
                }
            }
        }
        for entry in packages {
            let owner = entry.programs.owner().to_string();
            if self.stale(&owner, entry.generation) {
                continue;
            }
            let listed = entry
                .programs
                .programs()
                .iter()
                .map(ToString::to_string)
                .collect();
            self.activate(&owner, entry.generation, listed);
        }
    }

    /// The active programs of `owner`.
    #[must_use]
    pub fn active(&self, owner: &str) -> Option<Vec<String>> {
        self.owners
            .get(owner)
            .and_then(|lists| lists.active.clone())
            .map(|(_, names)| names)
    }
}
