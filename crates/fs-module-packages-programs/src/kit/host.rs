//! A pretended workflow host: the model of its rules, with the fate of each call planned by the row.
//!
//! Pattern: Test Double (fake and spy) - every word is written to the timeline (with whether the ONE lock was held), then meets its
//! fate: answered by the model, dropped (never arrived, no answer), lost (applied, but the answer never came), or refused. A
//! dropped or lost call moves the clock by the call bound. A host that refuses the seat answers every word that arrives with
//! `Refused(NotYourSeat)`.
use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use super::clock::StepClock;
use super::host_model::Model;
use super::log::{Asked, Event, Log};
use super::store::MemoryStore;
use crate::{
    Answer, Attempt, CallContext, Generation, JobStore, Owner, ProgramsCall, Reason, SyncPage,
    TableGeneration, Word, WorkflowHost,
};

/// What happens to one call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    /// The model answers.
    Answered,
    /// Never arrived: `Unreachable`.
    Dropped,
    /// Arrived and applied, the answer lost: `Unreachable`.
    Lost,
    /// Refused with this reason, nothing applied.
    Refused(Reason),
}

/// The pretended workflow host.
pub struct FakeWorkflowHost {
    model: Mutex<Model>,
    plans: Mutex<BTreeMap<&'static str, VecDeque<Fate>>>,
    down: AtomicBool,
    seat_refused: AtomicBool,
    clock: Arc<StepClock>,
    call: Duration,
    store: Arc<MemoryStore>,
    log: Log,
}

impl FakeWorkflowHost {
    /// A host that moves `clock` by `call` for a call with no answer and looks at the lock of `store`.
    #[must_use]
    pub fn new(clock: Arc<StepClock>, call: Duration, store: Arc<MemoryStore>, log: Log) -> Self {
        Self {
            model: Mutex::new(Model::default()),
            plans: Mutex::new(BTreeMap::new()),
            down: AtomicBool::new(false),
            seat_refused: AtomicBool::new(false),
            clock,
            call,
            store,
            log,
        }
    }

    /// The next calls of `word` meet `fates`, in order; after them the host answers (or is down).
    ///
    /// # Panics
    /// When a row poisoned the host.
    pub fn plan(&self, word: Word, fates: &[Fate]) {
        self.plans
            .lock()
            .expect("host")
            .entry(word.name())
            .or_default()
            .extend(fates);
    }

    /// The host is down (every call without a planned fate is dropped), or up again.
    pub fn set_down(&self, down: bool) {
        self.down.store(down, Ordering::SeqCst);
    }

    /// The door refuses the package host's seat (or the seat is not the one the host's permit names).
    pub fn refuse_seat(&self, refused: bool) {
        self.seat_refused.store(refused, Ordering::SeqCst);
    }

    /// The model (to read it, or to switch a host-side mutant on).
    ///
    /// # Panics
    /// When a row poisoned the host.
    pub fn model(&self) -> MutexGuard<'_, Model> {
        self.model.lock().expect("host")
    }

    fn answer(&self, asked: Asked, apply: &dyn Fn(&mut Model) -> Answer) -> Answer {
        let word = asked.word;
        self.log.push(Event::Asked(asked));
        let planned = self
            .plans
            .lock()
            .expect("host")
            .get_mut(word.name())
            .and_then(VecDeque::pop_front);
        let fate = planned.unwrap_or(if self.down.load(Ordering::SeqCst) {
            Fate::Dropped
        } else {
            Fate::Answered
        });
        match fate {
            Fate::Dropped => {
                self.clock.advance(self.call);
                Answer::Unreachable
            }
            Fate::Refused(reason) => Answer::Refused(reason),
            _ if self.seat_refused.load(Ordering::SeqCst) => Answer::Refused(Reason::NotYourSeat),
            Fate::Answered => apply(&mut self.model()),
            Fate::Lost => {
                apply(&mut self.model());
                self.clock.advance(self.call);
                Answer::Unreachable
            }
        }
    }

    fn asked(
        &self,
        word: Word,
        context: &CallContext,
        owner: &Owner,
        attempt: Option<Attempt>,
    ) -> Asked {
        Asked {
            word,
            context: context.clone(),
            owner: owner.to_string(),
            generation: attempt.map(|attempt| attempt.generation),
            key: attempt.map(|attempt| attempt.key),
            table: attempt.map(|attempt| attempt.table_generation),
            page: None,
            names: Vec::new(),
            lock_held: self.store.lock().is_held(),
        }
    }
}

impl WorkflowHost for FakeWorkflowHost {
    fn stage(&self, context: &CallContext, programs: &ProgramsCall, attempt: Attempt) -> Answer {
        let owner = programs.owner();
        let names: Vec<String> = programs
            .programs()
            .iter()
            .map(ToString::to_string)
            .collect();
        let mut asked = self.asked(Word::Install, context, owner, Some(attempt));
        asked.names.clone_from(&names);
        let key = owner.to_string();
        self.answer(asked, &|model| model.stage(&key, attempt, names.clone()))
    }

    fn commit(&self, context: &CallContext, owner: &Owner, attempt: Attempt) -> Answer {
        let key = owner.to_string();
        self.answer(
            self.asked(Word::Commit, context, owner, Some(attempt)),
            &|model| model.commit(&key, attempt),
        )
    }

    fn uninstall(
        &self,
        context: &CallContext,
        owner: &Owner,
        generation: Generation,
        table: TableGeneration,
    ) -> Answer {
        let key = owner.to_string();
        let mut asked = self.asked(Word::Uninstall, context, owner, None);
        asked.generation = Some(generation);
        asked.table = Some(table);
        self.answer(asked, &|model| model.uninstall(&key, generation, table))
    }

    fn sync(&self, context: &CallContext, table: &SyncPage) -> Answer {
        let asked = Asked {
            word: Word::Sync,
            context: context.clone(),
            owner: String::new(),
            generation: None,
            key: None,
            table: Some(table.table_generation),
            page: Some((table.page, table.pages)),
            names: table
                .packages
                .iter()
                .map(|entry| entry.programs.owner().to_string())
                .collect(),
            lock_held: self.store.lock().is_held(),
        };
        self.answer(asked, &|model| model.sync(table))
    }
}
