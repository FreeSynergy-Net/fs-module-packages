//! Pattern: Command (handler) in a Registry. A package change is answered with the name of its job, never with
//! "installed": the job says how it ended.
//!
//! A step opens a job once (Idempotent Receiver, `Records::open`). `job.cancel` writes nothing: stopping a job twice is
//! stopping it once.

use std::rc::Rc;
use std::sync::Arc;

use fs_kernel_catalogs::software::{Offers, PackageName};
use fs_kernel_interfaces::module::{Applied, Refusal};
use fs_kernel_interfaces::object::{Handler, Handlers, Keyed, Presence, Reply, Stamped};
use fs_kernel_service_kit::args::parse_step;
use fs_kernel_service_kit::refusal::refusal_of;
use fs_kernel_types::BasicValue as _;
use fs_objects::By;

use crate::actions::{Action, Install, Order, Update};
use crate::core::Unit;
use crate::jobs::{Job, JobId, Progress, Stoppable};
use crate::open::Open;
use crate::removal::Uninstall;

/// The record of a command. No command here takes an argument, and a version expectation only where `expects`:
/// refused, never ignored.
pub(crate) fn record(sent: &Stamped, expects: bool) -> Result<&str, Refusal> {
    let asked = &sent.command().what;
    if !asked.args.is_empty() {
        return Err(Refusal::from_wire(
            "bad-arguments",
            400,
            "this command takes no argument",
            None,
        ));
    }
    if !expects && asked.expect.is_some() {
        return Err(Refusal::from_wire(
            "unsupported",
            501,
            "no expect here",
            None,
        ));
    }
    asked
        .record
        .as_deref()
        .ok_or_else(|| Refusal::from_wire("bad-arguments", 400, "no record", None))
}

pub(crate) fn done(record: &str, word: &str) -> Applied {
    let mut applied = Applied::default();
    record.clone_into(&mut applied.record);
    word.clone_into(&mut applied.text);
    applied
}

/// Who writes the job of this command, with its step if it has one.
fn writer(sent: &Stamped) -> Result<By, Refusal> {
    let asked = &sent.command().what;
    let person = sent.who().person();
    let by = By::new(person.id.canonical(), person.clone());
    let step = match &asked.step {
        Some(s) => parse_step(&s.run, &s.step).map_err(|p| refusal_of(&p))?,
        None => None,
    };
    Ok(match step {
        Some((run, step)) => by.step_for(&run, &step, &asked.canonical()),
        None => by,
    })
}

/// A package change as a command: check, open the job, answer, work.
struct Change(Arc<dyn Action>);

impl Keyed for Change {
    fn key(&self) -> &'static str {
        self.0.key()
    }
}

impl Handler<Unit> for Change {
    fn run<'a>(&'a self, unit: &'a Unit, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move {
            let name = record(sent, self.0.expects())?;
            let by = writer(sent)?;
            let package = PackageName::new(name)
                .filter(|n| n.as_str() == name)
                .ok_or_else(|| {
                    Refusal::from_wire("bad-arguments", 400, "not a package name", None)
                })?;
            let mut order = Order {
                desk: unit.desk.clone(),
                package,
                who: sent.who().clone(),
                at: sent.at(),
                stop: Stoppable::new(),
                expect: sent.command().what.expect.clone(),
            };
            self.0.check(&order, unit.offers.as_ref()).await?;
            let (id, stop) = order.desk.open_job(&order.package, order.at)?;
            order.stop = stop;
            let job = Job {
                id: id.clone(),
                package: order.package.clone(),
                command: self.0.key().to_owned(),
                progress: Progress::Running,
                from: None,
                with: Vec::new(),
            };
            match order.desk.records.open(&by, &job).await {
                Ok(None) => {}
                // This step already opened its job: it is named again, nothing runs.
                Ok(Some(old)) => {
                    order.desk.close_job(&id);
                    return Ok(done(&old.0, "repeated"));
                }
                Err(why) => {
                    order.desk.close_job(&id);
                    return Err(why);
                }
            }
            let (action, underway) = (self.0.clone(), unit.underway.clone());
            let offers = unit.offers.clone();
            // The job goes on when the caller leaves; a stopping door waits for it.
            tokio::task::spawn_local(async move {
                let _ = underway
                    .run_to_end(run_job(action, offers, order, job))
                    .await;
            });
            Ok(done(&id.0, "started"))
        })
    }
}

async fn run_job(action: Arc<dyn Action>, offers: Rc<dyn Offers>, order: Order, mut job: Job) {
    let ended = {
        let _one = order.desk.working.lock().await;
        action.work(&order, offers.as_ref(), &mut job).await
    };
    job.progress = ended.map_or_else(|stop| Progress::of(&stop), |()| Progress::Done);
    let by = order.who.person();
    // A job that cannot be written stays "running" and is "interrupted" at the next start: never "done".
    if order.desk.records.note(by, &job).await.is_ok() {
        let _ = order.desk.records.prune(by).await;
    }
    order.desk.close_job(&job.id);
}

/// `job.cancel`.
struct Cancel;

impl Keyed for Cancel {
    fn key(&self) -> &'static str {
        "job.cancel"
    }
}

impl Handler<Unit> for Cancel {
    fn run<'a>(&'a self, unit: &'a Unit, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move {
            let id = JobId(record(sent, false)?.to_owned());
            unit.desk.stop_job(&id)?;
            Ok(done(&id.0, "stopping"))
        })
    }
}

/// The changes of a package: the ONE place of registration.
fn changes() -> [Arc<dyn Action>; 3] {
    [Arc::new(Install), Arc::new(Update), Arc::new(Uninstall)]
}

/// The commands offered on a package this module installed. A hint for the menus, never a right: the door asks the
/// rules again for every call.
pub(crate) fn offered_on(now: &Presence) -> Vec<String> {
    let all = changes().into_iter().filter(|c| c.offered(now));
    let mut offered: Vec<String> = all.map(|c| c.key().to_owned()).collect();
    // what is there can be started
    if matches!(now, Presence::Present(_)) {
        offered.push(Open.key().to_owned());
    }
    offered
}

/// The commands offered on a package this module has no record of: install while the system has nothing, nothing else
/// (update and uninstall answer `not-installed`).
pub(crate) fn offered_on_absent(now: &Presence) -> Vec<String> {
    let all = changes().into_iter().filter(|c| c.offered_absent(now));
    all.map(|c| c.key().to_owned()).collect()
}

/// The commands offered on a job: only a running one can be stopped.
pub(crate) fn offered_on_job(job: &Job) -> Vec<String> {
    let running = job.progress == Progress::Running;
    running
        .then(|| Cancel.key().to_owned())
        .into_iter()
        .collect()
}

/// Every command of the module.
pub(crate) fn handlers() -> Handlers<Unit> {
    let mut all: Vec<Box<dyn Handler<Unit>>> = vec![Box::new(Cancel), Box::new(Open)];
    for change in changes() {
        all.push(Box::new(Change(change)));
    }
    let mut handlers = Handlers::new();
    for one in all {
        handlers
            .register(one)
            .expect("the command keys are different, non-empty constants");
    }
    handlers
}
