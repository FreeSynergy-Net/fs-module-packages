//! Pattern: Command (one object per change) in a Template Method: [`Action::check`] answers at once what cannot be
//! done, [`Action::work`] is the job. A new change is a new object.

use std::sync::Arc;

use fs_kernel_catalogs::software::{OfferRef, Offered, Offers, PackageName};
use fs_kernel_interfaces::module::{Context, Refusal, RevisionToken};
use fs_kernel_interfaces::object::Presence;
use fs_kernel_types::Utc;
use fs_package::{Machine, Reason, Stop};

use crate::adopt;
use crate::desk::{Desk, reason};
use crate::jobs::{Job, Stoppable, said};
use crate::neighbour::no_offer;
use crate::offer_view;
use crate::order;
use crate::placing::{Placing, absent, installed, presence, put, quiet, still_absent, still_older};
use crate::records::Installed;
use crate::resolve;
use crate::shown;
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
    /// The revision of the row the sender saw (`Invocation.expect`).
    pub(crate) expect: Option<RevisionToken>,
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

    /// Whether the command carries the revision its sender saw; a change that does not refuses one.
    fn expects(&self) -> bool {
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
    Refusal::from_wire("rejected", 409, &said(stop), None)
}

/// The offer as the module catalog says it now; an answer to another question is not believed.
pub(crate) async fn offer(offers: &dyn Offers, asked: &OfferRef) -> Result<Offered, Refusal> {
    let found = offers.offer(asked).await.map_err(|why| no_offer(&why))?;
    if !asked.accepts(&found) {
        return Err(Refusal::from_wire(
            "rejected",
            409,
            "offer-of-another-package",
            None,
        ));
    }
    Ok(found)
}

/// The record of this module: nothing else is ever updated or removed.
pub(crate) async fn own(order: &Order) -> Result<(Installed, Arc<dyn OsObject>), Refusal> {
    let record = order
        .desk
        .records
        .of(&order.package)
        .await?
        .ok_or_else(|| Refusal::from_wire("not-installed", 409, "not-installed", None))?;
    let on = order.desk.system(&record.backend)?;
    Ok((record, on))
}

/// `set-changed` unless what would be installed now is what the sender saw.
fn as_shown(
    order: &Order,
    on: &dyn OsObject,
    first: &Offered,
    along: &[Offered],
) -> Result<(), Stop> {
    let machine = offer_view::machine(&on.targets());
    let now = shown::revision(&order.desk, &machine, first, along)?;
    shown::seen(order.expect.as_ref(), &now)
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
            let along = resolve::required(order, offers, on.clone(), &first).await;
            let along = along.map_err(|s| refused(&s))?;
            as_shown(order, on.as_ref(), &first, &along).map_err(|s| refused(&s))
        })
    }

    /// The revision of the row stands for the set the person was shown.
    fn expects(&self) -> bool {
        true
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
            // Never more, fewer or others than the person was shown.
            as_shown(order, on.as_ref(), &first, &along)?;
            // The job names every package before the first download.
            job.with = resolve::names(&along);
            let noted = order.desk.records.note(order.who.person(), job).await;
            noted.map_err(|r| reason("job-not-recorded", &r))?;
            let to = Placing {
                machine: offer_view::machine(&on.targets()),
                on,
                key: self.key(),
                activity: "Create",
                before: still_absent,
                adopting: false,
                came_with: None,
            };
            put(order, offers, job, first, along, to).await
        })
    }
}

/// `package.update`: only to a newer version, from the source and on the system that has it, while it does not run.
pub(crate) struct Update;

/// What an update starts from: the record of the module and its system, or - for a package without a record - the system
/// that PROVES the package came from our channel (`adopt.rs`); nothing else is ever updated.
async fn basis(order: &Order) -> Result<(Option<Installed>, Arc<dyn OsObject>), Refusal> {
    if order.desk.records.of(&order.package).await?.is_none() {
        return Ok((None, adopt::adoptable(order).await?));
    }
    let (record, on) = own(order).await?;
    Ok((Some(record), on))
}

/// The offer of the source the package came from (any source for a package without a record), and the machine with what
/// is installed as its floor.
async fn newer(
    order: &Order,
    offers: &dyn Offers,
    record: Option<&Installed>,
    on: Arc<dyn OsObject>,
) -> Result<(Offered, Machine), Stop> {
    let asked = record.map_or_else(
        || OfferRef::any_source(order.package.clone()),
        |r| OfferRef::from_source(r.source.clone(), order.package.clone()),
    );
    let found = offer(offers, &asked)
        .await
        .map_err(|r| reason("catalog", &r))?;
    // An update that needs other packages is not built: refused, never done without them.
    if !found.offer().requires.is_empty() || resolve::unread(&found) {
        return Err(Reason::new("update-with-requirements"));
    }
    let by = order::named(found.order()).ok_or_else(|| Reason::new("version-order-unknown"))?;
    let has = installed(&presence(order, on.clone()).await?)?;
    let machine = offer_view::machine(&on.targets())
        .above(offer_view::floor(&has, by).ok_or_else(|| Reason::new("catalog-offer-broken"))?);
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
            let (record, on) = basis(order).await?;
            quiet(order, on.clone()).await.map_err(|s| refused(&s))?;
            let found = newer(order, offers, record.as_ref(), on).await;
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
            let (record, on) = basis(order).await.map_err(|r| reason("refused", &r))?;
            let (first, machine) = newer(order, offers, record.as_ref(), on.clone()).await?;
            job.from = Some(first.provenance().clone());
            let to = Placing {
                machine,
                on,
                key: self.key(),
                activity: "Update",
                before: still_older,
                // no record: the package is adopted, and only after the system proved our channel again right before the switch
                adopting: record.is_none(),
                came_with: record.and_then(|r| r.came_with),
            };
            put(order, offers, job, first, Vec::new(), to).await
        })
    }
}
