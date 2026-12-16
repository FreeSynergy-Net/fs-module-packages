//! Two processes: the real module catalog (its core, its door, the shell's `serve`) listens in a process of its own, and
//! the packages module reads the offers over the read link it declares (`DoorStart::reads_at`). The offer tree arrives
//! whole, the set that comes along resolves and installs, and the page names apart: not running, not read yet, no such
//! package. The child is this test binary again; NO other program is started.
//!
//! Pattern: black-box test; Test double only for the catalog's file source and for the machine.
#![cfg(unix)]
#![allow(clippy::result_large_err)] // `Refusal` is the refusal type of the contract

mod catalog;
#[path = "../door/world.rs"]
#[allow(dead_code)]
mod world;

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use fs_catalog_service::{CatalogCore, door};
use fs_interfaces::module::{PageQuery, RecordView, Value};
use fs_interfaces::object::{Dispatch, Router};
use fs_kernel_catalogs::software::{OfferRef, OfferRefusal, Offers, PackageName};
use fs_kernel_registry::Registry;
use fs_kernel_service_shell::DoorStart as _;
use fs_kernel_signing::Verifier;
use fs_package::{Fetch, Shelf, ShelfLimits};
use fs_package_service::{
    Desk, DeskParts, PackagesCore, PackagesMaker, PackagesModule, Records, offers_of,
};
use fs_rpc::handled::Handled;
use fs_rpc::{Caller, Guarded, Maker as _, OsUserIsPerson, Start, own_user_id, socket_neighbours};
use fs_types::{CheckedName as _, ProviderName};

use catalog::{CatalogProcess, File, Me, me, neighbour, store};
use world::{Check, Machine, NAME, Net, World};

/// The folder of the child catalog; set only in the child.
const CHILD: &str = "FS_TEST_CATALOG_FOLDER";
/// Set in the child that reads its catalog file at the start.
const READ: &str = "FS_TEST_CATALOG_READ";
const DEP: &str = "fs-module-dep";
const SOURCE: &str = "freesynergy";

/// The child: serves until it is ended. In the parent this is no test at all.
#[test]
fn catalog_process() {
    let Some(folder) = std::env::var_os(CHILD).map(PathBuf::from) else {
        return;
    };
    let words = [
        OsString::from("--socket"),
        folder.join("catalog.sock").into(),
        OsString::from("--data"),
        folder.join("catalog").into(),
    ];
    let service = CatalogProcess {
        read: std::env::var_os(READ).is_some(),
    };
    let words = words.into_iter().collect();
    let _ = fs_kernel_service_shell_07::serve(&service, words, &Me, &mut io::stderr());
}

/// The read links exactly as the shell makes them for the module of its own, at the socket of this test.
fn links(folder: &Path) -> Router {
    let socket = folder.join("catalog.sock");
    socket_neighbours(
        &ProviderName::parse("packages").unwrap(),
        &PackagesModule.reads_at(),
        |_| Some(socket.clone()),
        |_| {},
    )
    .unwrap()
}

fn name(text: &str) -> OfferRef {
    OfferRef::any_source(PackageName::new(text).unwrap())
}

/// Asks until the child listens.
async fn once_listening(offers: &dyn Offers) {
    for _ in 0..600 {
        match offers.offer(&name(NAME)).await {
            Err(OfferRefusal::Unreachable) => tokio::time::sleep(Duration::from_millis(50)).await,
            _ => return,
        }
    }
    panic!("the catalog process does not answer");
}

async fn row(packages: &dyn Dispatch, package: &str) -> RecordView {
    let mut query = PageQuery::default();
    "single-record@1.2.0".clone_into(&mut query.form);
    package.clone_into(&mut query.scope);
    let page = packages.page(&world::kind_of("package"), query).await;
    page.unwrap().records.remove(0)
}

fn value<'a>(row: &'a RecordView, path: &str) -> &'a str {
    let found = row.values.iter().find(|v| v.path == path);
    found.map_or("", |v| v.text.as_str())
}

async fn installed(packages: &dyn Dispatch) -> (String, String) {
    let mut command = world::command_of("Package", "package.install").on(NAME);
    command.what.expect = row(packages, NAME).await.revision;
    let id = packages.send(command).await.unwrap().record;
    for _ in 0..500 {
        let mut query = PageQuery::default();
        "rows@1.0.0".clone_into(&mut query.form);
        "job".clone_into(&mut query.scope);
        let page = packages.page(&world::kind_of("job"), query).await.unwrap();
        let one = page.records.iter().find(|r| r.id == id).expect("listed");
        if value(one, "state") != "running" {
            return (
                value(one, "state").to_owned(),
                value(one, "reason").to_owned(),
            );
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the job does not end");
}

/// The offer as a linked program reads it from the same catalog, to compare the socket's with.
async fn linked_offer(folder: &Path) -> String {
    let caller = fs_rpc_07::Caller::new(fs_rpc_07::own_user_id().unwrap(), None);
    let start =
        fs_rpc_07::Start::new(folder.join("linked"), fs_rpc_07::OsUserIsPerson).with_owner(me());
    let records = fs_catalog_service::Records::new(store(&folder.join("l.db")).await);
    let core = CatalogCore::new(records, Arc::new(File), me(), start.underway());
    let catalog = door(core, start.ports().unwrap()).await.unwrap();
    let owner = catalog.linked(catalog.ports().seat(&caller, None).map(Rc::new));
    let mut refresh = world::command_of("CatalogSource", "source.refresh");
    refresh.what.args = vec![Value::new("id", SOURCE)];
    owner.send(refresh).await.unwrap();
    let readable = fs_rpc_07::Made::readable(&catalog).expect("the catalog publishes");
    let holder = fs_rpc_07::ProviderName::parse("packages").unwrap();
    let reads = fs_kernel_rights_07::KindSet::of(PackagesMaker.reads().iter().cloned());
    let mut router = Router::new();
    router
        .add(Box::new(readable.reader_for(&holder, &reads, &caller)))
        .unwrap();
    let found = offers_of(Rc::new(router)).offer(&name(NAME)).await;
    format!("{:?}", found.unwrap())
}

#[test]
fn the_packages_module_reads_a_catalog_that_runs_as_its_own_process() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let world = World::new("unused");
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    tokio::task::LocalSet::new().block_on(&rt, async {
        let shelf = Shelf::new(ShelfLimits::default());
        let mut fetch: Registry<dyn Fetch> = Registry::new();
        fetch.register(Box::new(Net(world.clone()))).unwrap();
        let mut verifiers: Registry<dyn Verifier> = Registry::new();
        verifiers.register(Box::new(Check(world.clone()))).unwrap();
        let desk = Desk::new(DeskParts {
            records: Records::new(store(&dir.join("p.db")).await),
            systems: vec![Arc::new(Machine::new(&world, &shelf))],
            fetch,
            verifiers: Arc::new(verifiers),
            shelf,
            folder: dir.to_owned(),
        })
        .unwrap();
        let start = Start::new(dir.join("data"), OsUserIsPerson)
            .with_owner(me())
            .with_neighbours(links(dir));
        let offers = offers_of(start.neighbours());
        let core = PackagesCore::new(desk, offers.clone(), me(), start.underway());
        let door = Guarded::new(Handled::new(core).unwrap(), start.ports().unwrap());
        let caller = Caller::new(own_user_id().unwrap(), None);
        let packages = door.linked(door.ports().seat(&caller, None).map(Rc::new));

        // 1: the catalog is not running.
        let away = row(&packages, NAME).await;
        assert!(away.may.is_empty(), "{:?}", away.may);
        assert_eq!(
            value(&away, "reason"),
            "The catalog is not running or does not answer."
        );

        // 2: it is started later, and has not read yet: the same link finds it.
        let unread = neighbour(dir, false);
        once_listening(offers.as_ref()).await;
        assert_eq!(
            value(&row(&packages, NAME).await, "reason"),
            "The catalog has not been read yet."
        );
        drop(unread);

        // 3: started again, with its file read.
        let _catalog = neighbour(dir, true);
        once_listening(offers.as_ref()).await;
        assert_eq!(
            value(&row(&packages, "nothing").await, "reason"),
            "The catalog offers no package of this name."
        );

        // The tree arrives whole: the same offer as over the linked reader, mirrors and requirement included.
        let found = offers.offer(&name(NAME)).await.unwrap();
        assert_eq!(found.offer().requires.len(), 1);
        let copies = &found.offer().releases[0].artifacts[0].mirrors;
        assert_eq!(copies.len(), 2);
        assert_eq!(format!("{found:?}"), linked_offer(dir).await);

        let shown = row(&packages, NAME).await;
        assert_eq!(value(&shown, "with"), DEP);
        assert_eq!(shown.may, ["package.install"]);
        let done = ("done".to_owned(), String::new());
        assert_eq!(installed(&packages).await, done);
    });
    let changes = world.get().changes.join(";");
    assert!(changes.contains(NAME) && changes.contains(DEP), "{changes}");
}
