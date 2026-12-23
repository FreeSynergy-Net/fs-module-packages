//! The packages of the catalog that are on the system although this module did not put them there.
//!
//! Pattern: Adapter (what the system answers for an offered name, as the row of the list). Read-only: one question
//! `package.state` per offered name, under the person who asks, never a command that changes the system, never root.
//! Without a catalog, or without a system, the part is empty and the page shows the records of the module alone.

use std::sync::Arc;

use fs_kernel_catalogs::software::PackageName;
use fs_kernel_interfaces::module::{Context, RecordView, Value};
use fs_kernel_interfaces::object::{Keyed as _, Presence};
use fs_package::Reason;

use crate::actions::{Action as _, Update};
use crate::adopt;
use crate::desk::Desk;
use crate::listing::{Listed, OfferNames};
use crate::open::Open;
use crate::pages::{now, view};
use crate::records::Installed;
use crate::system::OsObject;
use crate::why;

/// The most offered names asked about in one go; more is refused (nothing is listed), never cut.
const MOST_ASKED: usize = 200;

/// What the system says of each of `asked`, in one blocking step; for a package it HAS also whether it proves our channel
/// as its origin (one `package.origin` question each, at most [`MOST_ASKED`] in all). Blocking.
fn present(on: &dyn OsObject, asked: Vec<Listed>, who: &Context) -> Vec<(Listed, Presence, bool)> {
    let at = now();
    asked
        .into_iter()
        .map(|one| {
            let says = Desk::presence(on, &one.package, who, at);
            let ours = matches!(says, Presence::Present(_))
                && adopt::ours(on, &Desk::origin(on, &one.package, who, at));
            (one, says, ours)
        })
        .collect()
}

/// The row of a package the system has and this module has no record of. `ours`: the system proves that the installed
/// file is signed by our channel, so the installer may update it and from then on manage it.
fn row(one: &Listed, version: &str, system: &str, ours: bool) -> RecordView {
    let mut row = view(
        one.package.as_str(),
        vec![
            Value::new("label", one.package.as_str()),
            Value::new("version", version),
            Value::new("state", "not-ours"),
            Value::new("system", system),
            // No `source`: that field holds only the PROVEN origin of the installed file, and none is proven yet. The
            // catalog's offer is only said, as `offered-by`.
            Value::new("offered-by", &one.source.0),
        ],
    );
    // What the command does, and nothing more: Open works for a package of the catalog the system has (see `open.rs`);
    // Remove never does without a record; Update only when the origin of the installed file is PROVEN to be our channel's
    // signer (and the person is told it is adopted); every other answer, unknown included, is another source: fail closed.
    row.may = vec![Open.key().to_owned()];
    adopting(&mut row, one.package.as_str(), ours);
    row
}

/// What a row of a package without a record offers and says: Update with the sentence of the adoption, or Update greyed with
/// the reason `other-source`. The one place both pages use.
pub(crate) fn adopting(row: &mut RecordView, package: &str, ours: bool) {
    if ours {
        row.may.push(Update.key().to_owned());
        row.values.push(why::note(&Reason::new("adopts"), package));
    } else {
        row.values
            .push(why::reason(&Reason::new("other-source"), package));
    }
}

/// The rows of the offered packages the system has and `own` does not hold, in the order of the catalog.
pub(crate) async fn rows(
    desk: &Arc<Desk>,
    names: &dyn OfferNames,
    who: &Context,
    own: &[Installed],
) -> Vec<RecordView> {
    let on = match desk.preferred() {
        Ok(on) => on,
        Err(why) => {
            // never silent: the page then lists the records of this module only, and the log says why
            tracing::warn!(
                ?why,
                "no operating system object to ask: the Installed page lists the records of this module only"
            );
            return Vec::new();
        }
    };
    let ours: Vec<PackageName> = own.iter().map(|record| record.name.clone()).collect();
    of(on, names, who, &ours).await
}

/// The same over one OS object and the names of the records of the module.
pub(crate) async fn of(
    on: Arc<dyn OsObject>,
    names: &dyn OfferNames,
    who: &Context,
    ours: &[PackageName],
) -> Vec<RecordView> {
    let offered = match names.names().await {
        Ok(offered) => offered,
        Err(why) => {
            tracing::warn!(
                ?why,
                "the catalog names no packages: the list shows the records of this module only"
            );
            return Vec::new();
        }
    };
    let asked: Vec<Listed> = offered
        .into_iter()
        .filter(|one| !ours.contains(&one.package))
        .collect();
    if asked.len() > MOST_ASKED {
        tracing::warn!(
            names = asked.len(),
            "too many offered names to ask the system about: the list shows the records of this module only"
        );
        return Vec::new();
    }
    let (who, key, backend) = (who.clone(), on.key().to_owned(), on);
    let answered =
        tokio::task::spawn_blocking(move || present(backend.as_ref(), asked, &who)).await;
    let Ok(answered) = answered else {
        tracing::warn!(
            "the question to the system did not finish: the list shows the records of this module only"
        );
        return Vec::new();
    };
    answered
        .iter()
        .filter_map(|(one, says, ours)| match says {
            Presence::Present(version) => Some(row(one, version.as_str(), &key, *ours)),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
#[path = "outside_tests.rs"]
mod tests;
