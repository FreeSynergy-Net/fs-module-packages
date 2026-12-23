//! Two processes: the REAL released catalog service runs as a process of its own (the binary named by
//! `FS_CATALOG_SERVICE_BIN`), and the packages module reads it over the read link it declares (`DoorStart::reads_at`),
//! the same socket link the shell makes. The page names apart: the catalog not running, then running and not read yet.
//! Without the variable the test prints why and passes without running (there is no catalog binary to start).
//!
//! What this cannot prove: an offer tree over the socket, and an install from it. The released service reads only signed
//! catalogs of https Git sources, so a test cannot feed it a file; the offer, its tree, its set of needs and the install
//! are proven over the read link in `tests/catalog_link.rs` against a fake catalog instead.
//!
//! Pattern: black-box test; Test double only for the machine.
#![cfg(unix)]
#![allow(clippy::result_large_err)] // `Refusal` is the refusal type of the contract

#[path = "../door/world.rs"]
#[allow(dead_code, unused_imports)]
mod world;

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use fs_kernel_catalogs::software::{OfferRef, OfferRefusal, Offers, PackageName};
use fs_kernel_interfaces::module::{PageQuery, RecordView};
use fs_kernel_interfaces::object::Dispatch;
use fs_kernel_registry::Registry;
use fs_kernel_signing::Verifier;
use fs_kernel_types::{
    BasicValue as _, CheckedName as _, PersonArt, PersonRef, ProviderName, Reference,
};
use fs_kernel_way::Caller;
use fs_objects::{OpenOptions, TursoStore};
use fs_package::{Fetch, Shelf, ShelfLimits};
use fs_package_service::{Desk, DeskParts, PackagesCore, PackagesModule, Records, offers_of};
use fs_rpc::handled::Handled;
use fs_rpc::{Guarded, OsUserIsPerson, Reach, Start, own_user_id, socket_neighbours};

use fs_kernel_interfaces::object::Router;
use fs_kernel_service_shell::DoorStart as _;
use world::{Check, Machine, NAME, Net, World};

/// The path of the released catalog service binary; the test is skipped (with this said) when it is not set.
const BINARY: &str = "FS_CATALOG_SERVICE_BIN";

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

/// The running catalog process; ended when dropped.
struct Neighbour(Child);

impl Drop for Neighbour {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Starts the released service on the socket and data folder below `folder`.
fn neighbour(binary: &Path, folder: &Path) -> Neighbour {
    let child = Command::new(binary)
        .arg("--socket")
        .arg(folder.join("catalog.sock"))
        .arg("--data")
        .arg(folder.join("catalog"))
        .env("XDG_RUNTIME_DIR", folder)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    Neighbour(child)
}

/// The read links exactly as the shell makes them for the module of its own, at the socket of this test.
fn links(folder: &Path) -> Router {
    let socket = folder.join("catalog.sock");
    socket_neighbours(
        &ProviderName::parse("packages").unwrap(),
        &PackagesModule.reads_at(),
        |_| {
            Some(Reach::named(
                std::sync::Arc::new(fs_os_unix_way::UnixWay),
                &socket.to_string_lossy(),
            ))
        },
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

#[test]
fn the_packages_module_reads_a_catalog_that_runs_as_its_own_process() {
    let Some(binary) = std::env::var_os(BINARY)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
    else {
        println!(
            "SKIPPED: {BINARY} is not set (the path of the released fs-catalog-service binary)"
        );
        return;
    };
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
        let start = Start::new(data_dir(&dir.join("data")), OsUserIsPerson)
            .with_owner(me())
            .with_neighbours(links(dir));
        let offers = offers_of(start.neighbours());
        let core = PackagesCore::new(desk, offers.clone(), me(), start.underway());
        let door = Guarded::new(Handled::new(core).unwrap(), start.ports().unwrap());
        let caller = Caller::made_up(own_user_id().unwrap(), None);
        let packages = door.linked(door.ports().seat(&caller, None).map(Rc::new));

        // 1: the catalog is not running.
        let away = row(&packages, NAME).await;
        assert!(away.may.is_empty(), "{:?}", away.may);
        assert_eq!(
            value(&away, "reason"),
            "The catalog is not running or does not answer."
        );

        // 2: it is started later and has read nothing: the same link finds it, the catalog lets the packages module
        // read (else this would say "not running"), and the page says "not read yet".
        let _catalog = neighbour(&binary, dir);
        once_listening(offers.as_ref()).await;
        assert_eq!(
            value(&row(&packages, NAME).await, "reason"),
            "The catalog has not been read yet."
        );
        assert!(matches!(
            offers.offer(&name(NAME)).await,
            Err(OfferRefusal::NotRead)
        ));
    });
}

/// The private data folder of a test (made on the spot, as the program makes its own).
fn data_dir(path: &std::path::Path) -> fs_rpc::PrivateDataDir {
    fs_rpc::PrivateDataDir::prepare(path).expect("a private folder")
}
