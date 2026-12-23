//! Pattern: Unit test with doubles - a pretended system that answers `Present` for some names and `Absent` for the
//! rest, and a pretended catalog; no real rpm.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use fs_kernel_catalogs::SourceId;
use fs_kernel_catalogs::software::TargetId;
use fs_kernel_catalogs::software::{OfferRefusal, PackageName};
use fs_kernel_interfaces::module::{Actor, Applied, Caller, Context, RecordView};
use fs_kernel_interfaces::object::{Host, Keyed, OsBackend, Presence, Reply, Stamped};
use fs_kernel_interfaces::owner::fake::sample;

use super::of;
use crate::listing::{Listed, NamesReply, OfferNames};
use crate::system::OsObject;

/// A system with these packages (name, version); every other name is absent. Counts the commands it ran.
struct System {
    has: BTreeMap<&'static str, &'static str>,
    /// What `package.origin` answers by name (the wire words); a name not here answers `unknown`.
    origins: BTreeMap<&'static str, &'static str>,
    /// The key the channel of this system is signed with.
    channel: Option<&'static str>,
    asked: AtomicUsize,
    origin_asked: AtomicUsize,
    other_commands: AtomicUsize,
    /// How long each question takes (a real one starts an external process); zero for most tests.
    delay: std::time::Duration,
    /// Questions inside `run` right now, and the most there ever were at once.
    current: AtomicUsize,
    most: AtomicUsize,
}

impl Keyed for System {
    fn key(&self) -> &'static str {
        "rpm"
    }
}

impl OsBackend for System {
    fn fits(&self, _: &Host) -> bool {
        true
    }

    fn serves(&self, key: &str) -> bool {
        key == "package.state" || key == "package.origin"
    }

    fn run<'a>(&'a self, sent: &'a Stamped) -> Reply<'a, Applied> {
        let now = self.current.fetch_add(1, Ordering::SeqCst) + 1;
        self.most.fetch_max(now, Ordering::SeqCst);
        std::thread::sleep(self.delay);
        self.current.fetch_sub(1, Ordering::SeqCst);
        let what = &sent.command().what;
        let mut answer = Applied::default();
        if what.command == "package.state" {
            self.asked.fetch_add(1, Ordering::Relaxed);
            let name = what.record.clone().unwrap_or_default();
            answer.text = match self.has.get(name.as_str()) {
                Some(version) => Presence::present(version).reply(),
                None => Presence::Absent.reply(),
            };
        } else if what.command == "package.origin" {
            self.origin_asked.fetch_add(1, Ordering::Relaxed);
            let name = what.record.clone().unwrap_or_default();
            answer.text = (*self.origins.get(name.as_str()).unwrap_or(&"unknown")).to_owned();
        } else {
            self.other_commands.fetch_add(1, Ordering::Relaxed);
        }
        Box::pin(std::future::ready(Ok(answer)))
    }
}

impl OsObject for System {
    fn backend(&self) -> &dyn OsBackend {
        self
    }

    fn targets(&self) -> Vec<TargetId> {
        Vec::new()
    }

    fn channel_signer(&self) -> Option<fs_lib_package_command::Fingerprint> {
        self.channel
            .and_then(fs_lib_package_command::Fingerprint::parse)
    }
}

fn system(has: &[(&'static str, &'static str)]) -> Arc<System> {
    Arc::new(System {
        has: has.iter().copied().collect(),
        origins: BTreeMap::new(),
        channel: Some(CHANNEL),
        asked: AtomicUsize::new(0),
        origin_asked: AtomicUsize::new(0),
        other_commands: AtomicUsize::new(0),
        delay: std::time::Duration::ZERO,
        current: AtomicUsize::new(0),
        most: AtomicUsize::new(0),
    })
}

/// A catalog that offers these packages from the source `reference`, or is not reachable.
struct Catalog(Option<Vec<&'static str>>);

impl OfferNames for Catalog {
    fn names(&self) -> NamesReply<'_> {
        let answer = match &self.0 {
            Some(all) => Ok(all
                .iter()
                .map(|name| Listed {
                    package: PackageName::new(name).unwrap(),
                    source: SourceId("reference".to_owned()),
                })
                .collect()),
            None => Err(OfferRefusal::Unreachable),
        };
        Box::pin(std::future::ready(answer))
    }
}

fn who() -> Context {
    let caller = Caller::Connection {
        system_id: "1000".to_owned(),
        system_name: None,
    };
    Context::from_connection(caller, Actor::Person, sample())
}

fn value<'a>(row: &'a RecordView, path: &str) -> &'a str {
    row.values
        .iter()
        .find(|v| v.path == path)
        .map_or("", |v| v.text.as_str())
}

fn names(all: &[&str]) -> Vec<PackageName> {
    all.iter().map(|n| PackageName::new(n).unwrap()).collect()
}

/// The key of our channel (40 hex digits); its key id is the last 16.
const CHANNEL: &str = "0123456789abcdef0123456789abcdef01234567";
const OFFERED: [&str; 4] = ["fs-alpha", "fs-beta", "fs-gamma", "fs-delta"];

#[tokio::test]
async fn offered_and_present_without_a_record_are_listed_as_not_ours() {
    let system = system(&[("fs-beta", "1.2.0"), ("fs-delta", "0.9.1"), ("other", "1")]);
    let rows = of(
        system.clone(),
        &Catalog(Some(OFFERED.to_vec())),
        &who(),
        &[],
    )
    .await;
    let labels: Vec<&str> = rows.iter().map(|r| value(r, "label")).collect();
    assert_eq!(labels, ["fs-beta", "fs-delta"]);
    assert_eq!(value(&rows[0], "state"), "not-ours");
    assert_eq!(value(&rows[0], "version"), "1.2.0");
    assert!(
        rows[0].values.iter().all(|v| v.path != "source"),
        "a not-ours row has no proven origin: no `source`"
    );
    assert_eq!(value(&rows[0], "offered-by"), "reference");
    assert_eq!(value(&rows[0], "system"), "rpm");
    assert_eq!(
        system.other_commands.load(Ordering::Relaxed),
        0,
        "read-only"
    );
}

#[tokio::test]
async fn a_row_without_a_record_offers_open_only_and_says_why_not_update() {
    let system = system(&[("fs-beta", "1.2.0")]);
    let rows = of(system, &Catalog(Some(OFFERED.to_vec())), &who(), &[]).await;
    assert_eq!(rows[0].may, ["package.open"]);
    assert!(rows[0].values.iter().any(|v| v.path == "reason"));
}

#[tokio::test]
async fn a_package_with_a_record_is_not_listed_twice() {
    let system = system(&[("fs-beta", "1.2.0"), ("fs-delta", "0.9.1")]);
    let ours = names(&["fs-beta"]);
    let rows = of(
        system.clone(),
        &Catalog(Some(OFFERED.to_vec())),
        &who(),
        &ours,
    )
    .await;
    let labels: Vec<&str> = rows.iter().map(|r| value(r, "label")).collect();
    assert_eq!(labels, ["fs-delta"]);
    assert_eq!(
        system.asked.load(Ordering::Relaxed),
        3,
        "a record is not even asked about"
    );
}

#[tokio::test]
async fn an_unreachable_catalog_lists_nothing_outside() {
    let system = system(&[("fs-beta", "1.2.0")]);
    let rows = of(system.clone(), &Catalog(None), &who(), &[]).await;
    assert_eq!(rows.len(), 0);
    assert_eq!(system.asked.load(Ordering::Relaxed), 0);
}

#[tokio::test]
async fn absent_packages_are_not_listed() {
    let rows = of(system(&[]), &Catalog(Some(OFFERED.to_vec())), &who(), &[]).await;
    assert_eq!(rows.len(), 0);
}

#[path = "outside_origin_tests.rs"]
mod origin;

#[path = "outside_guard_tests.rs"]
mod guard;
