//! Pattern: Template Method - the way every file takes onto the system (fetch, read the offer again, ask the system
//! again, command, record), and the questions to the system around it. What differs is handed in as [`Placing`].

use std::sync::Arc;

use fs_interfaces::module::Refusal;
use fs_interfaces::object::Presence;
use fs_kernel_catalogs::software::{OfferRef, Offered, Offers, Release};
use fs_package::{Machine, Reason, Ruling, Stop};

use crate::actions::{Order, offer, refused};
use crate::desk::{Desk, blocking, reason};
use crate::jobs::Job;
use crate::records::Installed;
use crate::system::OsObject;

/// What is asked of the system right before the switch, after a download that may have taken long. It gets the
/// machine the offer was judged for and the version that is about to be placed.
pub(crate) type Before = fn(&Order, &dyn OsObject, &Machine, &Release) -> Result<(), Stop>;

fn there(order: &Order, on: &dyn OsObject) -> Presence {
    Desk::presence(on, &order.package, &order.who, order.at)
}

/// A first install: only onto a name the system surely has nothing under.
pub(crate) fn still_absent(
    order: &Order,
    on: &dyn OsObject,
    _: &Machine,
    _: &Release,
) -> Result<(), Stop> {
    nothing_there(&there(order, on))
}

/// An update: still older than the new version (somebody else may have raised it), and not running.
pub(crate) fn still_older(
    order: &Order,
    on: &dyn OsObject,
    judged: &Machine,
    next: &Release,
) -> Result<(), Stop> {
    let floor = judged
        .floor
        .as_ref()
        .ok_or_else(|| Reason::new("installed-version-unknown"))?;
    match floor.at(installed(&there(order, on))?).rule(next) {
        Ruling::Pass => not_running(order, on),
        Ruling::Refuse(why) | Ruling::CannotDecide(why) => Err(why),
    }
}

fn nothing_there(there: &Presence) -> Result<(), Stop> {
    match there {
        Presence::Absent => Ok(()),
        Presence::Present(_) => Err(Reason::new("already-installed")),
        Presence::Unknown => Err(Reason::new("system-state-unknown")),
    }
}

/// The one installed version an update starts from.
pub(crate) fn installed(there: &Presence) -> Result<Release, Stop> {
    match there {
        Presence::Present(version) => {
            Release::new(version.as_str()).ok_or_else(|| Reason::new("installed-version-unknown"))
        }
        Presence::Absent => Err(Reason::new("not-installed-on-system")),
        Presence::Unknown => Err(Reason::new("installed-version-unknown")),
    }
}

pub(crate) fn not_running(order: &Order, on: &dyn OsObject) -> Result<(), Stop> {
    Desk::not_running(on, &order.package, &order.who, order.at)
}

pub(crate) async fn quiet(order: &Order, on: Arc<dyn OsObject>) -> Result<(), Stop> {
    let at = order.clone();
    blocking(move || not_running(&at, on.as_ref())).await
}

pub(crate) async fn presence(order: &Order, on: Arc<dyn OsObject>) -> Result<Presence, Stop> {
    let at = order.clone();
    blocking(move || Ok(there(&at, on.as_ref()))).await
}

/// Nothing may be there: no record of ours, and the system surely has nothing.
pub(crate) async fn absent(order: &Order, on: Arc<dyn OsObject>) -> Result<(), Refusal> {
    if order.desk.records.of(&order.package).await?.is_some() {
        return Err(Refusal::of("conflict", 409, "already-installed"));
    }
    let there = presence(order, on).await.map_err(|s| refused(&s))?;
    nothing_there(&there).map_err(|s| refused(&s))
}

/// One change that brings a file onto the system: what it is judged against and what it asks before the switch.
pub(crate) struct Placing {
    pub(crate) on: Arc<dyn OsObject>,
    pub(crate) machine: Machine,
    pub(crate) key: &'static str,
    pub(crate) activity: &'static str,
    pub(crate) before: Before,
}

/// Fetches and checks the file, reads the offer AGAIN from the same source, and places it. The record is written only
/// after the system said yes.
pub(crate) async fn put(
    order: &Order,
    offers: &dyn Offers,
    job: &mut Job,
    first: Offered,
    to: Placing,
) -> Result<(), Stop> {
    let source = first.provenance().source().clone();
    let again = OfferRef::from_source(source.clone(), order.package.clone());
    let (at, machine) = (order.clone(), to.machine.clone());
    let wanted = first.offer().clone();
    let checked = blocking(move || at.desk.fetch(&wanted, &machine, &at.stop)).await?;
    let now = offer(offers, &again)
        .await
        .map_err(|r| reason("catalog-changed", &r))?;
    if now.order() != first.order() {
        return Err(Reason::new("catalog-changed"));
    }
    job.from = Some(now.provenance().clone());
    let at = order.clone();
    let record = blocking(move || {
        let ready = at.desk.confirm(checked, now.offer(), &to.machine)?;
        let record = Installed {
            name: ready.package().clone(),
            version: ready.version().clone(),
            backend: to.on.key().to_owned(),
            digest: ready.digest().clone(),
            signer: ready.signer().to_owned(),
            source,
        };
        // After the check of signature and hash (a `Ready` exists only then), before the person is asked for root.
        at.desk.needs_met(to.on.as_ref(), &ready)?;
        (to.before)(&at, to.on.as_ref(), &to.machine, ready.version())?;
        at.stop.commit()?;
        Desk::place(to.key, to.activity, ready, to.on.as_ref(), &at.who, at.at)?;
        Ok(record)
    })
    .await?;
    let kept = order.desk.records.keep(order.who.person(), &record).await;
    kept.map_err(|r| reason("installed-but-not-recorded", &r))
}
