//! End to end in one process: a small fake catalog (`tests/catalog_link/fake.rs`, public interfaces only) behind the read link
//! the packages maker declares, the packages module reading the offer over it and installing onto the pretended machine.
//! NO test starts a program. The real released catalog is met in `tests/two_processes`.
//!
//! Pattern: black-box test; Test double for the catalog and for the machine.
#![cfg(unix)]
#![allow(clippy::result_large_err)] // `Refusal` is the refusal type of the contract

#[path = "door/world.rs"]
#[allow(dead_code)]
mod world;

use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use fs_kernel_catalogs::software::OFFER_KIND;
use fs_kernel_interfaces::module::PageQuery;
use fs_kernel_interfaces::object::{Dispatch, Router};
use fs_kernel_registry::Registry;
use fs_kernel_signing::Verifier;
use fs_kernel_types::{BasicValue as _, CheckedName, PersonArt, PersonRef, Reference};
use fs_kernel_way::Caller;
use fs_objects::{OpenOptions, Query, Store, TursoStore};
use fs_package::{Fetch, Shelf, ShelfLimits};
use fs_package_service::{Desk, DeskParts, PackagesCore, PackagesMaker, Records, offers_of};
use fs_rpc::handled::Handled;
use fs_rpc::{Guarded, Maker as _, OsUserIsPerson, Start, own_user_id};

use fake::{FakeCatalog, Shared};
use world::{Check, Machine, NAME, Net, World};

#[path = "catalog_link/fake.rs"]
mod fake;

const REFERENCE: &str = "freesynergy";
const OTHER: &str = "other";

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

/// The packages module over `dir`, composed as a root does it, reading the fake catalog over the read link; `test` gets
/// the catalog, the person's link to the packages and the store of the packages.
fn run(world: &World, test: impl AsyncFnOnce(&FakeCatalog, &dyn Dispatch, Arc<TursoStore>)) {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    tokio::task::LocalSet::new().block_on(&rt, async {
        let catalog = Arc::new(FakeCatalog::new(REFERENCE));
        // The link as a composition root makes it from the maker: its needs, its key, what it reads.
        let maker = PackagesMaker;
        assert!(maker.needs().contains(&"catalog"));
        let reads: Vec<_> = maker.reads().iter().map(CheckedName::as_str).collect();
        assert_eq!(reads, [OFFER_KIND]);
        let mut neighbours = Router::new();
        neighbours.add(Box::new(Shared(catalog.clone()))).unwrap();

        let caller = Caller::made_up(own_user_id().unwrap(), None);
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
        let start = Start::new(data_dir(&dir.join("data")), OsUserIsPerson)
            .with_owner(me())
            .with_neighbours(neighbours);
        let offers = offers_of(start.neighbours());
        let core = Handled::new(PackagesCore::new(desk, offers, me(), start.underway())).unwrap();
        let door = Guarded::new(core, start.ports().unwrap());
        let packages = door.linked(door.ports().seat(&caller, None).map(Rc::new));

        test(&catalog, &packages, kept).await;
    });
}

#[test]
fn an_offer_of_the_catalog_is_installed_over_the_read_link() {
    let world = World::new("unused");
    run(&world, async |catalog, packages, kept| {
        catalog.publish(REFERENCE, 1, "1.0.0");
        let done = ("done".to_owned(), String::new());
        assert_eq!(job(packages, "package.install").await, done);
        catalog.publish(REFERENCE, 2, "1.1.0");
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

#[test]
fn an_update_takes_only_the_source_the_package_came_from() {
    let world = World::new("unused");
    run(&world, async |catalog, packages, _| {
        catalog.add(OTHER);
        catalog.enable(REFERENCE, false);
        catalog.publish(OTHER, 1, "1.0.0");
        let done = ("done".to_owned(), String::new());
        assert_eq!(job(packages, "package.install").await, done);

        // The reference stands before `other` in the list and now offers a higher version.
        catalog.enable(REFERENCE, true);
        catalog.publish(REFERENCE, 1, "2.0.0");
        let update = world::command_of("Package", "package.update").on(NAME);
        assert!(packages.send(update).await.is_err());

        catalog.publish(OTHER, 2, "1.1.0");
        assert_eq!(job(packages, "package.update").await, done);
    });
    assert_eq!(
        world.get().changes,
        ["install tool 1.0.0", "install tool 1.1.0"]
    );
}

/// The private data folder of a test (made on the spot, as the program makes its own).
fn data_dir(path: &std::path::Path) -> fs_rpc::PrivateDataDir {
    fs_rpc::PrivateDataDir::prepare(path).expect("a private folder")
}
