//! Pattern: Strategy in a Registry (`FormTable`, one object per form) + Adapter (records as `RecordView`).
//! Which list `rows` shows is its scope: `job`, or `package` (also the empty scope).

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use fs_kernel_catalogs::software::{OfferRef, Offers, PackageName, Release};
use fs_kernel_interfaces::module::{
    Context, Page, PageQuery, RecordView, Refusal, RevisionToken, Value,
};
use fs_kernel_interfaces::object::Presence;
use fs_kernel_interfaces::object::Reply;
use fs_kernel_service_kit::forms::{FormKey, FormTable};
use fs_kernel_types::Utc;
use fs_package::{Floor, Machine, Reason, Ruling, Stop};

use crate::actions::{Order, offer};
use crate::adopt;
use crate::desk::Desk;
use crate::handlers::{offered_on, offered_on_absent};
use crate::job_row;
use crate::jobs::Stoppable;
use crate::listing::OfferNames;
use crate::neighbour;
use crate::order;
use crate::outside;
use crate::paging::{page, span, window};
use crate::records::Installed;
use crate::resolve;
use crate::shown::{self, listed};
use crate::system::OsObject;
use crate::why;

pub(crate) fn view(id: &str, values: Vec<Value>) -> RecordView {
    let mut view = RecordView::default();
    id.clone_into(&mut view.id);
    view.values = values;
    view
}

/// What the system answers now, asked with `package.state` under the reader.
async fn system_says(desk: &Desk, who: &Context, record: &Installed) -> Result<Presence, Refusal> {
    let Ok(on) = desk.system(&record.backend) else {
        return Ok(Presence::Unknown);
    };
    ask(on, who.clone(), record.name.clone()).await
}

async fn ask(on: Arc<dyn OsObject>, who: Context, name: PackageName) -> Result<Presence, Refusal> {
    let at = now();
    tokio::task::spawn_blocking(move || Desk::presence(on.as_ref(), &name, &who, at))
        .await
        .map_err(|e| Refusal::from_wire("internal", 500, &e.to_string(), None))
}

/// The row of a record: the version the system names, and whether it is the one this module put there.
async fn package_view(
    desk: &Desk,
    offers: &dyn Offers,
    who: &Context,
    record: &Installed,
) -> Result<RecordView, Refusal> {
    let now = system_says(desk, who, record).await?;
    let (version, state) = match &now {
        Presence::Present(v) if v.as_str() == record.version.as_str() => (v.as_str(), "installed"),
        Presence::Present(v) => (v.as_str(), "changed"),
        Presence::Absent => (record.version.as_str(), "absent"),
        Presence::Unknown => (record.version.as_str(), "not-confirmed"),
    };
    let mut row = view(
        record.name.as_str(),
        vec![
            Value::new("label", record.name.as_str()),
            Value::new("version", version),
            Value::new("state", state),
            Value::new("system", &record.backend),
            // Where the record says the file came from.
            Value::new("source", &record.source.0),
        ],
    );
    row.may = offered_on(&now);
    // A program that is up to date has no Update to press: the button is hidden, not only grey.
    if let Presence::Present(has) = &now {
        if !update_still_useful(offers, record, has.as_str()).await {
            row.may.retain(|key| key != "package.update");
        }
    }
    Ok(row)
}

/// Is a newer release of this package offered by the source it came from? Anything that cannot be decided (no offer read, no
/// order, a version that is not ordered) keeps the button: the door and the update check refuse with their reason anyway.
async fn update_still_useful(offers: &dyn Offers, record: &Installed, has: &str) -> bool {
    let asked = OfferRef::from_source(record.source.clone(), record.name.clone());
    let Ok(found) = offer(offers, &asked).await else {
        return true;
    };
    let (Some(by), Some(has)) = (order::named(found.order()), Release::new(has)) else {
        return true;
    };
    found
        .offer()
        .releases
        .first()
        .is_none_or(|top| !matches!(Floor::new(has, by).rule(&top.version), Ruling::Refuse(_)))
}

/// The row of a package this module has no record of: the system's answer, never a 404. `absent` offers install only.
async fn missing_view(
    desk: &Arc<Desk>,
    offers: &dyn Offers,
    who: &Context,
    name: &PackageName,
) -> RecordView {
    let now = match desk.preferred() {
        Ok(on) => ask(on, who.clone(), name.clone())
            .await
            .unwrap_or(Presence::Unknown),
        Err(_) => Presence::Unknown,
    };
    let (version, state) = match &now {
        Presence::Present(v) => (v.as_str(), "not-ours"),
        Presence::Absent => ("", "absent"),
        Presence::Unknown => ("", "not-confirmed"),
    };
    let mut row = view(
        name.as_str(),
        vec![
            Value::new("label", name.as_str()),
            Value::new("version", version),
            Value::new("state", state),
        ],
    );
    row.may = offered_on_absent(&now);
    if let (Presence::Present(_), Ok(on)) = (&now, desk.preferred()) {
        // The same proof as the list: Update only for a package the system proves is ours (no adoption without it).
        let (asked, sender, at) = (name.clone(), who.clone(), self::now());
        let proof =
            move || adopt::ours(on.as_ref(), &Desk::origin(on.as_ref(), &asked, &sender, at));
        let ours = tokio::task::spawn_blocking(proof).await.unwrap_or(false);
        outside::adopting(&mut row, name.as_str(), ours);
    }
    // Before the person says yes, the page names everything that comes along, and the revision of the row stands for
    // that set. When it cannot be worked out, the page says why and offers no install: silence would read as "nothing
    // comes along".
    if matches!(now, Presence::Absent) {
        match comes_along(desk, offers, who, name).await {
            Ok((along, revision)) => {
                if !along.is_empty() {
                    row.values.push(Value::new("with", &listed(&along)));
                }
                row.revision = Some(revision);
            }
            Err(stop) => {
                row.may.clear();
                row.values.push(why::reason(&stop, name.as_str()));
            }
        }
    }
    row
}

/// What an install of `name` would bring along now, and the revision of that set.
async fn comes_along(
    desk: &Arc<Desk>,
    offers: &dyn Offers,
    who: &Context,
    name: &PackageName,
) -> Result<(Vec<PackageName>, RevisionToken), Stop> {
    let order = Order {
        desk: desk.clone(),
        package: name.clone(),
        who: who.clone(),
        at: now(),
        stop: Stoppable::new(),
        expect: None,
    };
    let asked = OfferRef::any_source(name.clone());
    let first = offers
        .offer(&asked)
        .await
        .map_err(|why| Reason::new(neighbour::word(&why)))?;
    let on = desk.preferred().map_err(|_| Reason::new("unresolved"))?;
    let along = resolve::required(&order, offers, on.clone(), &first).await?;
    let machine = Machine::new(on.targets());
    let revision = shown::revision(desk, &machine, &first, &along)?;
    Ok((resolve::names(&along), revision))
}

pub(crate) fn now() -> Utc {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    Utc::from_millis(i64::try_from(since.as_millis()).unwrap_or(i64::MAX))
}

async fn jobs(desk: &Desk) -> Result<Vec<RecordView>, Refusal> {
    // The newest first.
    let all = desk.records.jobs().await?;
    Ok(all
        .into_iter()
        .rev()
        .map(|job| job_row::of(&job, view))
        .collect())
}

/// Pattern: Strategy - what draws one form.
pub(crate) trait Drawn: Send + Sync {
    /// The page of this form.
    fn page<'a>(
        &'a self,
        desk: &'a Arc<Desk>,
        offers: &'a dyn Offers,
        names: &'a dyn OfferNames,
        who: &'a Context,
        query: &'a PageQuery,
    ) -> Reply<'a, Page>;
}

/// `rows`: the list of its scope.
struct Rows;
/// `single-record`: the package its scope names.
struct One;

impl Drawn for Rows {
    fn page<'a>(
        &'a self,
        desk: &'a Arc<Desk>,
        offers: &'a dyn Offers,
        names: &'a dyn OfferNames,
        who: &'a Context,
        query: &'a PageQuery,
    ) -> Reply<'a, Page> {
        Box::pin(async move {
            // The two lists of this module, told apart in this one place.
            match query.scope.as_str() {
                "job" => {
                    let all = jobs(desk).await?;
                    let (part, next) = window(&all, query)?;
                    Ok(page(part.to_vec(), next, all.len()))
                }
                "" | "package" => {
                    // The records of this module first, then what the system has outside the installer.
                    let own = desk.records.installed().await?;
                    let outside = outside::rows(desk, names, who, &own).await;
                    let (total, from) = (own.len() + outside.len(), own.len());
                    let (places, next) = span(total, query)?;
                    let mut views = Vec::with_capacity(places.len());
                    for index in places {
                        match own.get(index) {
                            Some(record) => {
                                views.push(package_view(desk, offers, who, record).await?)
                            }
                            None => views.push(outside[index - from].clone()),
                        }
                    }
                    Ok(page(views, next, total))
                }
                _ => Err(Refusal::from_wire(
                    "unknown-scope",
                    404,
                    "package or job",
                    None,
                )),
            }
        })
    }
}

impl Drawn for One {
    fn page<'a>(
        &'a self,
        desk: &'a Arc<Desk>,
        offers: &'a dyn Offers,
        _: &'a dyn OfferNames,
        who: &'a Context,
        query: &'a PageQuery,
    ) -> Reply<'a, Page> {
        Box::pin(async move {
            let mut found = Vec::new();
            if let Some(name) = PackageName::new(&query.scope) {
                match desk.records.of(&name).await? {
                    Some(record) => found.push(package_view(desk, offers, who, &record).await?),
                    None => found.push(missing_view(desk, offers, who, &name).await),
                }
            }
            let total = found.len();
            Ok(page(found, String::new(), total))
        })
    }
}

/// The forms of the module: the ONE place of registration.
pub(crate) fn forms() -> FormTable<Box<dyn Drawn>> {
    let all: [(&str, Box<dyn Drawn>); 2] = [
        ("rows@1.1.0", Box::new(Rows)),
        ("single-record@1.2.0", Box::new(One)),
    ];
    let mut table = FormTable::new();
    for (form, drawn) in all {
        let key = FormKey::parse(form).expect("a constant form key");
        table.register(key, drawn).expect("two different forms");
    }
    table
}

#[cfg(test)]
#[path = "pages_forms_tests.rs"]
mod forms_tests;
