//! Pattern: Command (one object per change) in a Template Method: [`Action::check`] answers at once what cannot be
//! done, [`Action::work`] is the job. A new change is a new object.

use std::sync::Arc;

use fs_interfaces::module::{Context, Refusal};
use fs_interfaces::object::Presence;
use fs_kernel_catalogs::software::{OfferRef, Offered, Offers, PackageName};
use fs_package::{Floor, Machine, Reason, Stop};
use fs_types::Utc;

use crate::desk::{Desk, blocking, reason};
use crate::jobs::{Job, Stoppable, said};
use crate::neighbour::no_offer;
use crate::order;
use crate::placing::{
    Placing, absent, installed, not_running, presence, put, quiet, still_absent, still_older,
};
use crate::records::Installed;
use crate::resolve;
use crate::system::OsObject;

/// What one job works with. The offers are not part of it: they are asked on the module's thread, never inside the
/// blocking work.
#[derive(Clone)]
pub(crate) struct Order {
    pub(crate) desk: Arc<Desk>,
    pub(crate) package: PackageName,
    /// The sender of the command: the system gets the change under this person.
    pub(crate) who: Context,
    pub(crate) at: Utc,
    pub(crate) stop: Stoppable,
}

impl Order {
    /// The same order about another package of its set.
    pub(crate) fn about(&self, package: PackageName) -> Self {
        Self {
            package,
            ..self.clone()
        }
    }
}

/// Pattern: Command - one change of one package. Its futures run on the module's thread.
pub(crate) trait Action: Send + Sync {
    /// The command key.
    fn key(&self) -> &'static str;

    /// Whether it is offered on an installed package the system answers `now` for.
    fn offered(&self, _now: &Presence) -> bool {
        false
    }

    /// Whether it is offered on a package this module has NO record of, when the system answers `now` for it.
    fn offered_absent(&self, _now: &Presence) -> bool {
        false
    }

    /// What can be refused before a job is opened. Changes nothing.
    fn check<'a>(
        &'a self,
        order: &'a Order,
        offers: &'a dyn Offers,
    ) -> Later<'a, Result<(), Refusal>>;

    /// The job, under the package lock. What the catalog answered is written into `job`.
    fn work<'a>(
        &'a self,
        order: &'a Order,
        offers: &'a dyn Offers,
        job: &'a mut Job,
    ) -> Later<'a, Result<(), Stop>>;
}

/// A future of an action.
pub(crate) type Later<'a, T> = std::pin::Pin<Box<dyn Future<Output = T> + 'a>>;

pub(crate) fn refused(stop: &Stop) -> Refusal {
    Refusal::of("rejected", 409, &said(stop))
}

/// The offer as the module catalog says it now; an answer to another question is not believed.
pub(crate) async fn offer(offers: &dyn Offers, asked: &OfferRef) -> Result<Offered, Refusal> {
    let found = offers.offer(asked).await.map_err(|why| no_offer(&why))?;
    if !asked.accepts(&found) {
        return Err(Refusal::of("rejected", 409, "offer-of-another-package"));
    }
    Ok(found)
}

/// The record of this module: nothing else is ever updated or removed.
async fn own(order: &Order) -> Result<(Installed, Arc<dyn OsObject>), Refusal> {
    let record = order
        .desk
        .records
        .of(&order.package)
        .await?
        .ok_or_else(|| Refusal::of("not-installed", 409, "not-installed"))?;
    let on = order.desk.system(&record.backend)?;
    Ok((record, on))
}

/// `package.install`.
pub(crate) struct Install;

impl Action for Install {
    fn key(&self) -> &'static str {
        "package.install"
    }

    fn check<'a>(
        &'a self,
        order: &'a Order,
        offers: &'a dyn Offers,
    ) -> Later<'a, Result<(), Refusal>> {
        Box::pin(async move {
            let on = order.desk.preferred()?;
            absent(order, on.clone()).await?;
            let asked = OfferRef::any_source(order.package.clone());
            let first = offer(offers, &asked).await?;
            let along = resolve::required(order, offers, on, &first).await;
            along.map(drop).map_err(|s| refused(&s))
        })
    }

    /// Install is the one change of a package that is not there (and not ours): the system surely has nothing.
    fn offered_absent(&self, now: &Presence) -> bool {
        matches!(now, Presence::Absent)
    }

    fn work<'a>(
        &'a self,
        order: &'a Order,
        offers: &'a dyn Offers,
        job: &'a mut Job,
    ) -> Later<'a, Result<(), Stop>> {
        Box::pin(async move {
            let on = order.desk.preferred().map_err(|r| reason("system", &r))?;
            absent(order, on.clone())
                .await
                .map_err(|r| reason("refused", &r))?;
            let asked = OfferRef::any_source(order.package.clone());
            let first = offer(offers, &asked)
                .await
                .map_err(|r| reason("catalog", &r))?;
            job.from = Some(first.provenance().clone());
            let along = resolve::required(order, offers, on.clone(), &first).await?;
            // The job names every package before the first download.
            job.with = resolve::names(&along);
            let noted = order.desk.records.note(order.who.person(), job).await;
            noted.map_err(|r| reason("job-not-recorded", &r))?;
            let to = Placing {
                machine: Machine::new(on.targets()),
                on,
                key: self.key(),
                activity: "Create",
                before: still_absent,
                came_with: None,
            };
            put(order, offers, job, first, along, to).await
        })
    }
}

/// `package.update`: only to a newer version, from the source and on the system that has it, while it does not run.
pub(crate) struct Update;

/// The offer of the source the package came from, and the machine with what is installed as its floor.
async fn newer(
    order: &Order,
    offers: &dyn Offers,
    record: &Installed,
    on: Arc<dyn OsObject>,
) -> Result<(Offered, Machine), Stop> {
    let asked = OfferRef::from_source(record.source.clone(), order.package.clone());
    let found = offer(offers, &asked)
        .await
        .map_err(|r| reason("catalog", &r))?;
    // An update that needs other packages is not built: refused, never done without them.
    if !found.offer().requires.is_empty() || resolve::unread(&found) {
        return Err(Reason::new("update-with-requirements"));
    }
    let by = order::named(found.order()).ok_or_else(|| Reason::new("version-order-unknown"))?;
    let has = installed(&presence(order, on.clone()).await?)?;
    let machine = Machine::new(on.targets()).above(Floor::new(has, by));
    order.desk.admits(found.offer(), &machine)?;
    Ok((found, machine))
}

impl Action for Update {
    fn key(&self) -> &'static str {
        "package.update"
    }

    fn offered(&self, now: &Presence) -> bool {
        matches!(now, Presence::Present(_))
    }

    fn check<'a>(
        &'a self,
        order: &'a Order,
        offers: &'a dyn Offers,
    ) -> Later<'a, Result<(), Refusal>> {
        Box::pin(async move {
            let (record, on) = own(order).await?;
            quiet(order, on.clone()).await.map_err(|s| refused(&s))?;
            let found = newer(order, offers, &record, on).await;
            found.map(|_| ()).map_err(|s| refused(&s))
        })
    }

    fn work<'a>(
        &'a self,
        order: &'a Order,
        offers: &'a dyn Offers,
        job: &'a mut Job,
    ) -> Later<'a, Result<(), Stop>> {
        Box::pin(async move {
            let (record, on) = own(order).await.map_err(|r| reason("refused", &r))?;
            let (first, machine) = newer(order, offers, &record, on.clone()).await?;
            job.from = Some(first.provenance().clone());
            let to = Placing {
                machine,
                on,
                key: self.key(),
                activity: "Update",
                before: still_older,
                came_with: record.came_with,
            };
            put(order, offers, job, first, Vec::new(), to).await
        })
    }
}

/// `needed-by <program>`: the system would take every package that requires this one away with it.
async fn not_needed(order: &Order) -> Result<(), Stop> {
    let all = order.desk.records.installed().await;
    let all = all.map_err(|r| reason("records", &r))?;
    let needing = all
        .iter()
        .find(|r| r.name != order.package && r.requires.contains(&order.package));
    match needing {
        Some(by) => Err(Reason::new("needed-by").with(by.name.as_str())),
        None => Ok(()),
    }
}

/// `package.uninstall`: only what this module installed, while it does not run.
pub(crate) struct Uninstall;

impl Action for Uninstall {
    fn key(&self) -> &'static str {
        "package.uninstall"
    }

    /// Whatever this module installed, also when the system cannot be asked now.
    fn offered(&self, _: &Presence) -> bool {
        true
    }

    fn check<'a>(&'a self, order: &'a Order, _: &'a dyn Offers) -> Later<'a, Result<(), Refusal>> {
        Box::pin(async move {
            let (_, on) = own(order).await?;
            not_needed(order).await.map_err(|s| refused(&s))?;
            quiet(order, on).await.map_err(|s| refused(&s))
        })
    }

    fn work<'a>(
        &'a self,
        order: &'a Order,
        _: &'a dyn Offers,
        _: &'a mut Job,
    ) -> Later<'a, Result<(), Stop>> {
        Box::pin(async move {
            let (_, on) = own(order).await.map_err(|r| reason("refused", &r))?;
            not_needed(order).await?;
            let at = order.clone();
            blocking(move || {
                not_running(&at, on.as_ref())?;
                at.stop.commit()?;
                Desk::remove(on.as_ref(), &at.package, &at.who, at.at)
            })
            .await?;
            let gone = order
                .desk
                .records
                .forget(order.who.person(), &order.package)
                .await;
            gone.map_err(|r| reason("removed-but-still-recorded", &r))
        })
    }
}
