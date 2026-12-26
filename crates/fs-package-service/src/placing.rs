//! Pattern: Template Method - the way every set of files takes onto the system (fetch, read the offers again, ask the
//! system again, command, record), and the questions to the system around it. What differs is handed in as [`Placing`].

use std::sync::Arc;

use fs_kernel_catalogs::SourceId;
use fs_kernel_catalogs::software::{OfferRef, Offered, Offers, PackageName, Release};
use fs_kernel_interfaces::module::Refusal;
use fs_kernel_interfaces::object::Presence;
use fs_package::{Machine, Ready, Reason, Ruling, Stop};

use crate::actions::{Order, offer, refused};
use crate::adopt;
use crate::desk::{Desk, blocking, reason};
use crate::jobs::Job;
use crate::offer_view;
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
    match floor
        .at(offer_view::view_of(&installed(&there(order, on))?)?)
        .rule(&offer_view::view_of(next)?)
    {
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
        return Err(Refusal::from_wire(
            "conflict",
            409,
            "already-installed",
            None,
        ));
    }
    let there = presence(order, on).await.map_err(|s| refused(&s))?;
    nothing_there(&there).map_err(|s| refused(&s))
}

/// One change that brings files onto the system: what they are judged against and what it asks before the switch.
pub(crate) struct Placing {
    pub(crate) on: Arc<dyn OsObject>,
    pub(crate) machine: Machine,
    pub(crate) key: &'static str,
    pub(crate) activity: &'static str,
    pub(crate) before: Before,
    /// An update of a package without a record: the record is written only after the verified install, and right before the
    /// switch the system must still prove our channel and name the key that verified the file.
    pub(crate) adopting: bool,
    /// What the record of the asked package says it came with (an update keeps it).
    pub(crate) came_with: Option<PackageName>,
}

/// Whether the offer read again still says what the first reading said about order and needs.
fn unchanged(first: &Offered, now: &Offered) -> bool {
    let (a, b) = (first.offer(), now.offer());
    now.order() == first.order()
        && a.requires == b.requires
        && a.properties.get("requires/id") == b.properties.get("requires/id")
}

/// The record of one file of the set, `asked` being the package the person asked for.
fn record(
    asked: &PackageName,
    now: &Offered,
    ready: &Ready,
    to: &Placing,
    source: &SourceId,
) -> Result<Installed, Stop> {
    let name = offer_view::package_of(ready.package())?;
    let came_with = if name == *asked {
        to.came_with.clone()
    } else {
        Some(asked.clone())
    };
    Ok(Installed {
        name,
        version: offer_view::release_of(ready.version())?,
        backend: to.on.key().to_owned(),
        digest: ready.digest().clone(),
        signer: ready.signer().to_owned(),
        source: source.clone(),
        came_with,
        requires: now
            .offer()
            .requires
            .iter()
            .map(|r| r.name.clone())
            .collect(),
    })
}

/// Fetches and checks every file of the set, reads every offer AGAIN from the same source, and places them in one run.
/// No file is read by the system before all of them passed signature and hash. The records are written only after the
/// system said yes.
pub(crate) async fn put(
    order: &Order,
    offers: &dyn Offers,
    job: &mut Job,
    first: Offered,
    along: Vec<Offered>,
    to: Placing,
) -> Result<(), Stop> {
    let source = first.provenance().source().clone();
    let mut fetched = Vec::with_capacity(along.len() + 1);
    for first in std::iter::once(first).chain(along) {
        let (at, machine) = (order.clone(), to.machine.clone());
        let wanted = first.offer().clone();
        let checked = blocking(move || at.desk.fetch(&wanted, &machine, &at.stop)).await?;
        fetched.push((first, checked));
    }
    let mut read = Vec::with_capacity(fetched.len());
    for (first, checked) in fetched {
        let name = first.offer().name.clone();
        let again = OfferRef::from_source(source.clone(), name);
        let now = offer(offers, &again)
            .await
            .map_err(|r| reason("catalog-changed", &r))?;
        if !unchanged(&first, &now) {
            return Err(Reason::new("catalog-changed"));
        }
        if now.offer().name == order.package {
            job.from = Some(now.provenance().clone());
        }
        read.push((now, checked));
    }
    let (at, run) = (order.clone(), job.id.0.clone());
    let records = blocking(move || {
        let mut set = Vec::with_capacity(read.len());
        let mut records = Vec::with_capacity(read.len());
        for (now, checked) in read {
            let ready = at.desk.confirm(checked, now.offer(), &to.machine)?;
            records.push(record(&at.package, &now, &ready, &to, &source)?);
            set.push(ready);
        }
        // After every check of signature and hash (a `Ready` exists only then), before the person is asked for root.
        at.desk.needs_met(to.on.as_ref(), &set)?;
        if to.adopting {
            adopt::still_proven(to.on.as_ref(), &at, &set)?;
        }
        for ready in &set {
            let about = at.about(offer_view::package_of(ready.package())?);
            let version = offer_view::release_of(ready.version())?;
            (to.before)(&about, to.on.as_ref(), &to.machine, &version)?;
        }
        Desk::switch(to.key, to.activity, &run, set, to.on.as_ref(), &at)?;
        Ok(records)
    })
    .await?;
    let mut kept = Ok(());
    for one in &records {
        // Every one is tried: a record that fails does not hide the others.
        let written = order.desk.records.keep(order.who.person(), one).await;
        kept = kept.and(written.map_err(|r| reason("installed-but-not-recorded", &r)));
    }
    kept
}
