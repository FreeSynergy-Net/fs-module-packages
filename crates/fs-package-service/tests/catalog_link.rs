//! End to end in one process: the real module catalog behind its door, the read link its door makes for the packages
//! maker, the packages module reading the offer over it and installing onto the pretended machine. NO test starts a
//! program.
//!
//! Pattern: black-box test; Test double only for the catalog's file source and for the machine.
#![cfg(unix)]
#![allow(clippy::result_large_err)] // `Refusal` is the refusal type of the contract

#[path = "door/world.rs"]
#[allow(dead_code)]
mod world;

use std::collections::BTreeMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use fs_catalog_appstream::AppStreamCollection;
use fs_catalog_service::{CatalogCore, Reading, door};
use fs_interfaces::module::{PageQuery, Value};
use fs_interfaces::object::{Dispatch, Keyed, Router};
use fs_kernel_catalogs::{Exchange, Fetched, Source, SourceTrust, TrustRefusal, Vouched};
use fs_kernel_registry::Registry;
use fs_kernel_signing::{Digest, Verifier};
use fs_module_catalog::{Accepted, Expiry, HeldFloor};
use fs_objects::{OpenOptions, Query, Store, TursoStore};
use fs_package::{Fetch, Shelf, ShelfLimits};
use fs_package_service::{Desk, DeskParts, PackagesCore, PackagesMaker, Records, offers_of};
use fs_rpc::handled::Handled;
use fs_rpc::{Caller, Guarded, Maker, OsUserIsPerson, Start, own_user_id};
use fs_types::{BasicValue as _, CheckedName, PersonArt, PersonRef, Reference};

use world::{Check, Machine, NAME, Net, SIGNATURE, World};

struct Trust;

impl Keyed for Trust {
    fn key(&self) -> &'static str {
        "fake"
    }
}

impl SourceTrust for Trust {
    fn check(&self, _: &Fetched<'_>) -> Result<Vouched, TrustRefusal> {
        Err(TrustRefusal::Unsigned)
    }
}

const REFERENCE: &str = "freesynergy";
const OTHER: &str = "other";

/// The catalog file of each source: its serial and the one version of `tool`.
#[derive(Default)]
struct File(Mutex<BTreeMap<String, (u64, &'static str)>>);

impl File {
    fn text(&self, source: &str) -> Option<(u64, String)> {
        let (serial, version) = *self.0.lock().unwrap().get(source)?;
        let bytes = World::file(NAME, version);
        let text = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><components version="1.0" origin="t" fs-serial="{serial}"><component type="desktop-application"><id>{NAME}</id><name>{NAME}</name><summary>s</summary><releases><release version="{version}"><artifacts><artifact type="binary" platform="x86_64-linux-gnu" fs-format="rpm" fs-signature="{SIGNATURE}"><location>https://example.org/{NAME}/{version}</location><checksum type="sha256">{}</checksum><size type="download">{}</size></artifact></artifacts></release></releases><custom><value key="fs:kind">program</value></custom></component></components>"#,
            Digest::of(&bytes).as_str(),
            bytes.len()
        );
        Some((serial, text))
    }
}

impl Reading for File {
    fn read(&self, source: &Source, _: HeldFloor) -> Result<Accepted, String> {
        let (serial, text) = self.text(&source.id.0).ok_or("no file")?;
        let vouched = Vouched::by(&Trust, serial, Digest::of(text.as_bytes()));
        let reading = AppStreamCollection::new()
            .read(text.as_bytes(), &vouched)
            .map_err(|e| format!("{e:?}"))?;
        Ok(Accepted {
            entries: reading.entries,
            skipped: reading.skipped,
            vouched: vec![vouched],
            unhashed: None,
            expires: Expiry::default(),
        })
    }

    fn kept(&self, source: &Source, floor: HeldFloor) -> Result<Accepted, String> {
        self.read(source, floor)
    }
}

fn me() -> PersonRef {
    PersonRef {
        id: Reference::parse("urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e01").unwrap(),
        art: PersonArt::Person,
        abzug: None,
    }
}

async fn store(path: &Path) -> Arc<TursoStore> {
    let options = OpenOptions::default().with_owner(me());
    Arc::new(TursoStore::open_with(path, options).await.unwrap())
}

async fn publish(
    catalog: &dyn Dispatch,
    file: &File,
    source: &str,
    serial: u64,
    version: &'static str,
) {
    let held = (serial, version);
    file.0.lock().unwrap().insert(source.to_owned(), held);
    let mut refresh = world::command_of("CatalogSource", "source.refresh");
    refresh.what.args = vec![Value::new("id", source)];
    catalog.send(refresh).await.unwrap();
}

async fn job(packages: &dyn Dispatch, key: &str) -> (String, String) {
    let mut command = world::command_of("Package", key).on(NAME);
    if key == "package.install" {
        // as a host does after the yes: the revision of the row it shows
        let mut query = PageQuery::default();
        "single-record@1.2.0".clone_into(&mut query.form);
        NAME.clone_into(&mut query.scope);
        let row = packages
            .page(&world::kind_of("package"), query)
            .await
            .unwrap()
            .records
            .remove(0);
        command.what.expect = row.revision;
    }
    let id = packages.send(command).await.unwrap().record;
    for _ in 0..500 {
        let mut query = PageQuery::default();
        "rows@1.1.0".clone_into(&mut query.form);
        "job".clone_into(&mut query.scope);
        let rows = packages
            .page(&world::kind_of("job"), query)
            .await
            .unwrap()
            .records;
        let one = rows.iter().find(|r| r.id == id).expect("listed");
        let value = |path: &str| {
            let found = one.values.iter().find(|v| v.path == path);
            found.map_or(String::new(), |v| v.text.clone())
        };
        if value("state") != "running" {
            return (value("state"), value("reason"));
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the job does not end");
}

/// Both modules over `dir`, composed as a root does it; `test` gets the owner's link to the catalog, the person's link
/// to the packages, the files of the catalog and the store of the packages.
fn run(
    world: &World,
    test: impl AsyncFnOnce(&dyn Dispatch, &dyn Dispatch, &File, Arc<TursoStore>),
) {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    tokio::task::LocalSet::new().block_on(&rt, async {
        let file: Arc<File> = Arc::default();
        // The released module catalog serves its door with fs-rpc 0.7: its half of this composition uses that kit, and
        // only the contract's `Link` crosses to the packages half. One kit again when the catalog is on 0.9.
        let caller = fs_rpc_07::Caller::new(fs_rpc_07::own_user_id().unwrap(), None);
        let start =
            fs_rpc_07::Start::new(dir.join("catalog"), fs_rpc_07::OsUserIsPerson).with_owner(me());
        let records = fs_catalog_service::Records::new(store(&dir.join("c.db")).await);
        let core = CatalogCore::new(records, file.clone(), me(), start.underway());
        let catalog = door(core, start.ports().unwrap()).await.unwrap();
        let owner = catalog.linked(catalog.ports().seat(&caller, None).map(Rc::new));

        // The link as a composition root makes it from the maker: its needs, its key, what it reads.
        let maker = PackagesMaker;
        assert!(maker.needs().contains(&"catalog"));
        let holder = fs_rpc_07::ProviderName::parse(maker.key()).unwrap();
        let readable = fs_rpc_07::Made::readable(&catalog).expect("the catalog publishes");
        let reads = fs_kernel_rights_07::KindSet::of(maker.reads().iter().cloned());
        let reader = readable.reader_for(&holder, &reads, &caller);
        let mut neighbours = Router::new();
        neighbours.add(Box::new(reader)).unwrap();

        let caller = Caller::new(own_user_id().unwrap(), None);
        let shelf = Shelf::new(ShelfLimits::default());
        let mut fetch: Registry<dyn Fetch> = Registry::new();
        fetch.register(Box::new(Net(world.clone()))).unwrap();
        let mut verifiers: Registry<dyn Verifier> = Registry::new();
        verifiers.register(Box::new(Check(world.clone()))).unwrap();
        let kept = store(&dir.join("p.db")).await;
        let desk = Desk::new(DeskParts {
            records: Records::new(kept.clone()),
            systems: vec![Arc::new(Machine::new(world, &shelf))],
            fetch,
            verifiers: Arc::new(verifiers),
            shelf,
            folder: dir.to_owned(),
        })
        .unwrap();
        let start = Start::new(dir.join("data"), OsUserIsPerson)
            .with_owner(me())
            .with_neighbours(neighbours);
        let offers = offers_of(start.neighbours());
        let core = Handled::new(PackagesCore::new(desk, offers, me(), start.underway())).unwrap();
        let door = Guarded::new(core, start.ports().unwrap());
        let packages = door.linked(door.ports().seat(&caller, None).map(Rc::new));

        test(&owner, &packages, &file, kept).await;
    });
}

#[test]
fn an_offer_of_the_real_catalog_is_installed_over_the_read_link() {
    let world = World::new("unused");
    run(&world, async |owner, packages, file, kept| {
        publish(owner, file, REFERENCE, 1, "1.0.0").await;
        let done = ("done".to_owned(), String::new());
        assert_eq!(job(packages, "package.install").await, done);
        publish(owner, file, REFERENCE, 2, "1.1.0").await;
        assert_eq!(job(packages, "package.update").await, done);

        // Where each came from is in the job record.
        let mut query = Query::default();
        query.object_type = Some("fs:PackageJob".to_owned());
        let jobs = Store::query(&*kept, &query).await.unwrap();
        let mut from: Vec<(String, u64)> = jobs
            .iter()
            .map(|j| {
                let from = &j.content["fs:from"];
                assert_eq!(from["fs:vouched"][0], "fake");
                let source = from["fs:source"].as_str().unwrap().to_owned();
                (source, from["fs:serial"].as_u64().unwrap())
            })
            .collect();
        from.sort();
        assert_eq!(
            from,
            [("freesynergy".to_owned(), 1), ("freesynergy".to_owned(), 2)]
        );
    });
    assert_eq!(
        world.get().changes,
        ["install tool 1.0.0", "install tool 1.1.0"]
    );
}

async fn change(catalog: &dyn Dispatch, key: &str, args: &[(&str, &str)]) {
    let mut command = world::command_of("CatalogSource", key);
    command.what.args = args.iter().map(|(p, t)| Value::new(p, t)).collect();
    catalog.send(command).await.unwrap();
}

#[test]
fn an_update_takes_only_the_source_the_package_came_from() {
    let world = World::new("unused");
    run(&world, async |owner, packages, file, _| {
        let url = "https://example.org/Catalog";
        change(owner, "source.add", &[("id", OTHER), ("url", url)]).await;
        let off = [("id", REFERENCE), ("enabled", "false")];
        change(owner, "source.enable", &off).await;
        publish(owner, file, OTHER, 1, "1.0.0").await;
        let done = ("done".to_owned(), String::new());
        assert_eq!(job(packages, "package.install").await, done);

        // The reference stands before `other` in the list and now offers a higher version.
        let on = [("id", REFERENCE), ("enabled", "true")];
        change(owner, "source.enable", &on).await;
        publish(owner, file, REFERENCE, 1, "2.0.0").await;
        let update = world::command_of("Package", "package.update").on(NAME);
        assert!(packages.send(update).await.is_err());

        publish(owner, file, OTHER, 2, "1.1.0").await;
        assert_eq!(job(packages, "package.update").await, done);
    });
    assert_eq!(
        world.get().changes,
        ["install tool 1.0.0", "install tool 1.1.0"]
    );
}
