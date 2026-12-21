//! Pattern: Strategy in a Registry (`FormTable`, one object per form) + Adapter (records as `RecordView`).
//! Which list `rows` shows is its scope: `job`, or `package` (also the empty scope).

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use fs_interfaces::module::{Context, Page, PageQuery, RecordView, Refusal, RevisionToken, Value};
use fs_interfaces::object::Presence;
use fs_interfaces::object::Reply;
use fs_kernel_catalogs::software::{OfferRef, Offers, PackageName};
use fs_kernel_service_kit::forms::{FormKey, FormTable};
use fs_package::{Machine, Reason, Stop};
use fs_types::Utc;

use crate::actions::Order;
use crate::desk::Desk;
use crate::handlers::{offered_on, offered_on_absent, offered_on_job};
use crate::jobs::Stoppable;
use crate::neighbour;
use crate::records::Installed;
use crate::resolve;
use crate::shown::{self, listed};
use crate::system::OsObject;
use crate::why;

/// The most records of one page.
const PAGE: usize = 200;

fn view(id: &str, values: Vec<Value>) -> RecordView {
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
        ],
    );
    row.may = offered_on(&now);
    Ok(row)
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

fn now() -> Utc {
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
        .map(|job| {
            let mut row = view(
                &job.id.0,
                vec![
                    Value::new("label", job.package.as_str()),
                    Value::new("command", &job.command),
                    Value::new("state", job.progress.word()),
                    Value::new("reason", job.progress.reason()),
                    why::of_job(&job.progress, job.package.as_str()),
                    Value::new("with", &listed(&job.with)),
                ],
            );
            row.may = offered_on_job(&job);
            row
        })
        .collect())
}

/// The part of `all` a query asks for; the cursor is the number of records before it.
fn window<'a, T>(all: &'a [T], query: &PageQuery) -> Result<(&'a [T], String), Refusal> {
    let from: usize = if query.cursor.is_empty() {
        0
    } else {
        query
            .cursor
            .parse()
            .map_err(|_| Refusal::from_wire("bad-arguments", 400, "not a cursor", None))?
    };
    let most = match usize::try_from(query.limit) {
        Ok(0) | Err(_) => PAGE,
        Ok(n) => n.min(PAGE),
    };
    let from = from.min(all.len());
    let to = from.saturating_add(most).min(all.len());
    let next = if to < all.len() {
        to.to_string()
    } else {
        String::new()
    };
    Ok((&all[from..to], next))
}

fn page(records: Vec<RecordView>, next: String, total: usize) -> Page {
    let mut page = Page::default();
    page.records = records;
    page.next = next;
    page.total = u64::try_from(total).ok();
    page
}

/// Pattern: Strategy - what draws one form.
pub(crate) trait Drawn: Send + Sync {
    /// The page of this form.
    fn page<'a>(
        &'a self,
        desk: &'a Arc<Desk>,
        offers: &'a dyn Offers,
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
        _: &'a dyn Offers,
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
                    let all = desk.records.installed().await?;
                    let (part, next) = window(&all, query)?;
                    let mut views = Vec::with_capacity(part.len());
                    for record in part {
                        views.push(package_view(desk, who, record).await?);
                    }
                    Ok(page(views, next, all.len()))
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
        who: &'a Context,
        query: &'a PageQuery,
    ) -> Reply<'a, Page> {
        Box::pin(async move {
            let mut found = Vec::new();
            if let Some(name) = PackageName::new(&query.scope) {
                match desk.records.of(&name).await? {
                    Some(record) => found.push(package_view(desk, who, &record).await?),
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
        ("rows@1.0.0", Box::new(Rows)),
        ("single-record@1.2.0", Box::new(One)),
    ];
    let mut table = FormTable::new();
    for (form, drawn) in all {
        let key = FormKey::parse(form).expect("a constant form key");
        table.register(key, drawn).expect("two different forms");
    }
    table
}
