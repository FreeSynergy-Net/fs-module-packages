//! Pattern: Builder - collects what one install brings along: the catalog's `requires`, followed to the end, from the
//! SAME source as the program, components only. Deliberately NOT here: downloads, files, the system's own
//! requirement lines (`needs.rs`) - this list is what the person is told and what the run installs.

use std::collections::VecDeque;
use std::sync::Arc;

use fs_kernel_catalogs::software::{
    OfferRef, OfferRefusal, Offered, Offers, PackageName, Release, Requirement, VersionOrder,
};
use fs_kernel_interfaces::object::Presence;
use fs_lib_package_command::Bounds;
use fs_package::{Machine, Reason, Stop};

use crate::actions::Order;
use crate::neighbour::word;
use crate::offer_view;
use crate::order;
use crate::placing::presence;
use crate::system::OsObject;

/// The numbers of one set: packages in one run, open runs, seconds from the first note to the commit. Data, one place:
/// the OS object takes the same.
pub(crate) const SET: Bounds = Bounds {
    packages: 8,
    open: 8,
    seconds: 600,
};

/// The one kind that may come along with a program. Data.
const REQUIRED_KIND: &str = "component";

/// An offer that needs others only in the old property, without the field of the contract: its needs are not known.
pub(crate) fn unread(found: &Offered) -> bool {
    let offer = found.offer();
    offer.requires.is_empty() && offer.properties.contains_key("requires/id")
}

fn met(need: &Requirement, has: &Release, by: Option<&dyn VersionOrder>) -> bool {
    need.release.is_none() || by.is_some_and(|order| need.met_by(has, order))
}

/// Why `name` cannot come along.
fn not(code: &'static str, name: &PackageName) -> Stop {
    Reason::new(code).with(name.as_str())
}

/// What the catalog offers of `name` from `from`, if it may come along.
async fn component(
    order: &Order,
    offers: &dyn Offers,
    machine: &Machine,
    asked: &OfferRef,
) -> Result<(Offered, Release), Stop> {
    let name = asked.package();
    // A catalog that is away or unread says so; only a package it does not hold is "not found".
    let found = offers.offer(asked).await.map_err(|why| match why {
        OfferRefusal::Unknown => not("required-not-found", name).with(word(&why)),
        _ => Reason::new(word(&why)),
    })?;
    if found.offer().properties.get("fs:kind").map(String::as_str) != Some(REQUIRED_KIND) {
        return Err(not("required-other-kind", name));
    }
    if unread(&found) {
        return Err(not("requires-not-resolved", name));
    }
    let version = order.desk.admitted(found.offer(), machine).map_err(|why| {
        let stop = not("required-not-offered", name);
        why.args().iter().fold(stop, |all, a| all.with(a))
    })?;
    Ok((found, version))
}

/// The offers that are installed together with `root`: everything it requires, and what those require, that the system
/// does not have. What the system has in a fitting version is left alone.
///
/// # Errors
/// `requires-not-resolved`, `needs-newer <name>`, `system-state-unknown <name>`, `too-many-required`,
/// `required-not-found`, `required-not-offered`, `required-other-kind`; `refused ...` for the root itself. Nothing was
/// downloaded.
pub(crate) async fn required(
    order: &Order,
    offers: &dyn Offers,
    on: Arc<dyn OsObject>,
    root: &Offered,
) -> Result<Vec<Offered>, Stop> {
    if unread(root) {
        return Err(Reason::new("requires-not-resolved"));
    }
    let machine = offer_view::machine(&on.targets());
    let by = order::named(root.order());
    let version = order.desk.admitted(root.offer(), &machine)?;
    let source = root.provenance().source().clone();
    // What is decided, by name: the release and whether it is on the system already. This also ends every cycle.
    let mut decided = vec![(order.package.clone(), version, false)];
    let mut open: VecDeque<Requirement> = root.offer().requires.iter().cloned().collect();
    let mut along = Vec::new();
    while let Some(need) = open.pop_front() {
        let name = need.name.clone();
        let unfit = |installed: bool| {
            let code = if installed {
                "needs-newer"
            } else {
                "required-not-offered"
            };
            not(code, &name)
        };
        if let Some((_, release, installed)) = decided.iter().find(|d| d.0 == name) {
            if !met(&need, release, by.as_deref()) {
                return Err(unfit(*installed));
            }
            continue;
        }
        let about = order.about(name.clone());
        match presence(&about, on.clone()).await? {
            Presence::Present(has) => {
                let has =
                    Release::new(has.as_str()).ok_or_else(|| not("system-state-unknown", &name))?;
                if !met(&need, &has, by.as_deref()) {
                    return Err(unfit(true));
                }
                decided.push((name, has, true));
            }
            Presence::Unknown => return Err(not("system-state-unknown", &name)),
            Presence::Absent => {
                if along.len() + 1 >= SET.packages {
                    return Err(not("too-many-required", &name));
                }
                let asked = OfferRef::from_source(source.clone(), name.clone());
                let (found, release) = component(order, offers, &machine, &asked).await?;
                if !met(&need, &release, by.as_deref()) {
                    return Err(unfit(false));
                }
                open.extend(found.offer().requires.iter().cloned());
                decided.push((name, release, false));
                along.push(found);
            }
        }
    }
    Ok(along)
}

/// The names of the offers that come along.
pub(crate) fn names(along: &[Offered]) -> Vec<PackageName> {
    along.iter().map(|o| o.offer().name.clone()).collect()
}
