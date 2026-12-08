//! Pattern: Command (one object per change) in a Template Method: [`Action::check`] answers at once what cannot be
//! done, [`Action::work`] is the job. A new change is a new object.

use std::cmp::Ordering;
use std::sync::Arc;

use fs_interfaces::module::{Context, Refusal};
use fs_kernel_catalogs::software::{Offer, PackageName, VersionOrder};
use fs_package::{Reason, Stop};
use fs_types::Utc;

use crate::desk::{Desk, blocking, needs_nothing, reason};
use crate::jobs::{Stoppable, said};
use crate::order::Strict;
use crate::records::Installed;
use crate::system::OsObject;

/// What one job works with.
#[derive(Clone)]
pub(crate) struct Order {
    pub(crate) desk: Arc<Desk>,
    pub(crate) package: PackageName,
    /// The sender of the command: the system gets the change under this person.
    pub(crate) who: Context,
    pub(crate) at: Utc,
    pub(crate) stop: Stoppable,
}

/// Pattern: Command - one change of one package. Its futures run on the module's thread.
pub(crate) trait Action: Send + Sync {
    /// The command key.
    fn key(&self) -> &'static str;

    /// What can be refused before a job is opened. Changes nothing.
    fn check<'a>(&'a self, order: &'a Order) -> Later<'a, Result<(), Refusal>>;

    /// The job, under the package lock.
    fn work<'a>(&'a self, order: &'a Order) -> Later<'a, Result<(), Stop>>;
}

/// A future of an action.
pub(crate) type Later<'a, T> = std::pin::Pin<Box<dyn Future<Output = T> + 'a>>;

fn refused(stop: &Stop) -> Refusal {
    Refusal::of("rejected", 409, &said(stop))
}

/// The current offer, from the module catalog.
async fn offer(order: &Order) -> Result<Offer, Refusal> {
    let (offers, package) = (order.desk.offers.clone(), order.package.clone());
    let found = tokio::task::spawn_blocking(move || offers.offer(&package))
        .await
        .map_err(|e| Refusal::of("internal", 500, &e.to_string()))??;
    if found.name != order.package {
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
        .ok_or_else(|| Refusal::of("unknown-record", 404, "not-installed-by-this-module"))?;
    let on = order.desk.system(&record.backend)?;
    Ok((record, on))
}

/// What is asked of the system right before the switch, after a download that may have taken long.
type Before = fn(&Order, &dyn OsObject) -> Result<(), Stop>;

/// A first install replaces nothing that could run.
fn nothing_runs(_: &Order, _: &dyn OsObject) -> Result<(), Stop> {
    Ok(())
}

fn not_running(order: &Order, on: &dyn OsObject) -> Result<(), Stop> {
    Desk::not_running(on, &order.package, &order.who, order.at)
}

async fn quiet(order: &Order, on: Arc<dyn OsObject>) -> Result<(), Stop> {
    let at = order.clone();
    blocking(move || not_running(&at, on.as_ref())).await
}

/// Nothing may be there: neither a record of ours nor a version the system names.
async fn absent(order: &Order, on: Arc<dyn OsObject>) -> Result<(), Refusal> {
    let record = order.desk.records.of(&order.package).await?;
    let package = order.package.clone();
    let there = blocking(move || Ok(on.installed(&package)))
        .await
        .map_err(|s| refused(&s))?;
    if record.is_some() || there.is_some() {
        return Err(Refusal::of("conflict", 409, "already-installed"));
    }
    Ok(())
}

/// Prepares and places the offer; the record is written only after the system said yes.
async fn put(
    order: &Order,
    on: Arc<dyn OsObject>,
    offer: Offer,
    key: &'static str,
    activity: &'static str,
    before: Before,
) -> Result<(), Stop> {
    let at = order.clone();
    let record = blocking(move || {
        let ready = at.desk.prepare(&offer, on.as_ref(), &at.stop)?;
        let record = Installed {
            name: ready.package().clone(),
            version: ready.version().clone(),
            backend: on.key().to_owned(),
            digest: ready.digest().clone(),
            signer: ready.signer().to_owned(),
        };
        before(&at, on.as_ref())?;
        at.stop.commit()?;
        at.desk
            .place(key, activity, ready, on.as_ref(), &at.who, at.at)?;
        Ok(record)
    })
    .await?;
    let kept = order.desk.records.keep(order.who.person(), &record).await;
    kept.map_err(|r| reason("installed-but-not-recorded", &r))
}

/// `package.install`.
pub(crate) struct Install;

impl Action for Install {
    fn key(&self) -> &'static str {
        "package.install"
    }

    fn check<'a>(&'a self, order: &'a Order) -> Later<'a, Result<(), Refusal>> {
        Box::pin(async move {
            let on = order.desk.preferred()?;
            absent(order, on).await?;
            needs_nothing(&offer(order).await?).map_err(|s| refused(&s))
        })
    }

    fn work<'a>(&'a self, order: &'a Order) -> Later<'a, Result<(), Stop>> {
        Box::pin(async move {
            let on = order.desk.preferred().map_err(|r| reason("system", &r))?;
            absent(order, on.clone())
                .await
                .map_err(|r| reason("refused", &r))?;
            let offer = offer(order).await.map_err(|r| reason("catalog", &r))?;
            needs_nothing(&offer)?;
            put(order, on, offer, self.key(), "Create", nothing_runs).await
        })
    }
}

/// `package.update`: only to a newer version, on the system that has it, while it does not run.
pub(crate) struct Update;

/// The offer, when its newest release for this system is newer than what is installed.
async fn newer(order: &Order, on: Arc<dyn OsObject>) -> Result<Offer, Stop> {
    let offer = offer(order).await.map_err(|r| reason("catalog", &r))?;
    needs_nothing(&offer)?;
    let (package, system) = (order.package.clone(), on.clone());
    let installed = blocking(move || Ok(system.installed(&package)))
        .await?
        .ok_or_else(|| Reason::new("installed-version-unknown"))?;
    let targets = on.targets();
    let next = offer
        .releases
        .iter()
        .find(|r| targets.iter().any(|t| r.artifact(t).is_some()))
        .ok_or_else(|| Reason::new("no-file-for-this-machine"))?;
    match Strict.place(&next.version, &installed) {
        Some(Ordering::Greater) => Ok(offer),
        Some(Ordering::Less | Ordering::Equal) => Err(Reason::new("not-newer")),
        None => Err(Reason::new("versions-not-ordered")),
    }
}

impl Action for Update {
    fn key(&self) -> &'static str {
        "package.update"
    }

    fn check<'a>(&'a self, order: &'a Order) -> Later<'a, Result<(), Refusal>> {
        Box::pin(async move {
            let (_, on) = own(order).await?;
            quiet(order, on.clone()).await.map_err(|s| refused(&s))?;
            newer(order, on).await.map(|_| ()).map_err(|s| refused(&s))
        })
    }

    fn work<'a>(&'a self, order: &'a Order) -> Later<'a, Result<(), Stop>> {
        Box::pin(async move {
            let (_, on) = own(order).await.map_err(|r| reason("refused", &r))?;
            let offer = newer(order, on.clone()).await?;
            put(order, on, offer, self.key(), "Update", not_running).await
        })
    }
}

/// `package.uninstall`: only what this module installed, while it does not run.
pub(crate) struct Uninstall;

impl Action for Uninstall {
    fn key(&self) -> &'static str {
        "package.uninstall"
    }

    fn check<'a>(&'a self, order: &'a Order) -> Later<'a, Result<(), Refusal>> {
        Box::pin(async move {
            let (_, on) = own(order).await?;
            quiet(order, on).await.map_err(|s| refused(&s))
        })
    }

    fn work<'a>(&'a self, order: &'a Order) -> Later<'a, Result<(), Stop>> {
        Box::pin(async move {
            let (_, on) = own(order).await.map_err(|r| reason("refused", &r))?;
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
