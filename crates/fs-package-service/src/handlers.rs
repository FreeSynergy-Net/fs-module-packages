//! Pattern: Command (handler) in a Registry. A package change is answered with the name of its job, never with
//! "installed": the job says how it ended.

use std::rc::Rc;
use std::sync::Arc;

use fs_interfaces::module::{Applied, Refusal};
use fs_interfaces::object::{Handler, Handlers, Keyed, Reply, Stamped};
use fs_kernel_catalogs::software::{Offers, PackageName};

use crate::actions::{Action, Install, Order, Uninstall, Update};
use crate::core::Unit;
use crate::jobs::{Job, JobId, Progress, Stoppable};

/// The record of a command. No command here takes an argument, a version expectation or a replay: refused, never
/// ignored.
fn record(sent: &Stamped) -> Result<&str, Refusal> {
    let asked = &sent.command().what;
    if !asked.args.is_empty() {
        return Err(Refusal::of(
            "bad-arguments",
            400,
            "this command takes no argument",
        ));
    }
    if asked.expect.is_some() || asked.step.is_some() {
        return Err(Refusal::of(
            "unsupported",
            501,
            "no expect and no step here",
        ));
    }
    asked
        .record
        .as_deref()
        .ok_or_else(|| Refusal::of("bad-arguments", 400, "no record"))
}

fn done(record: &str, word: &str) -> Applied {
    let mut applied = Applied::default();
    record.clone_into(&mut applied.record);
    word.clone_into(&mut applied.text);
    applied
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
            let name = record(sent)?;
            let package = PackageName::new(name)
                .filter(|n| n.as_str() == name)
                .ok_or_else(|| Refusal::of("bad-arguments", 400, "not a package name"))?;
            let mut order = Order {
                desk: unit.desk.clone(),
                package,
                who: sent.who().clone(),
                at: sent.at(),
                stop: Stoppable::new(),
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
            };
            if let Err(why) = order.desk.records.note(order.who.person(), &job).await {
                order.desk.close_job(&id);
                return Err(why);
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
            let id = JobId(record(sent)?.to_owned());
            unit.desk.stop_job(&id)?;
            Ok(done(&id.0, "stopping"))
        })
    }
}

/// Every command of the module: the ONE place of registration.
pub(crate) fn handlers() -> Handlers<Unit> {
    let all: [Box<dyn Handler<Unit>>; 4] = [
        Box::new(Change(Arc::new(Install))),
        Box::new(Change(Arc::new(Update))),
        Box::new(Change(Arc::new(Uninstall))),
        Box::new(Cancel),
    ];
    let mut handlers = Handlers::new();
    for one in all {
        handlers
            .register(one)
            .expect("the command keys are different, non-empty constants");
    }
    handlers
}
