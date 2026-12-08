//! The module through its door, over a pretended machine.
//!
//! Pattern: black-box test; the store is the real one in a folder of the test.
#![cfg(unix)]
#![allow(clippy::result_large_err)] // `Refusal` is the refusal type of the contract

mod world;

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use fs_interfaces::module::{PageQuery, RecordView, Refusal};
use fs_interfaces::object::{Command, Dispatch};
use fs_kernel_registry::Registry;
use fs_kernel_signing::Verifier;
use fs_objects::{OpenOptions, TursoStore};
use fs_package::{Fetch, Shelf, ShelfLimits};
use fs_package_service::{Desk, DeskParts, NoCatalog, Offers, PackagesCore, Records};
use fs_rpc::handled::Handled;
use fs_rpc::{ActorOfConnection, AllBots, Caller, Guarded, OsUserIsPerson, Start, own_user_id};
use fs_types::{BasicValue as _, PersonArt, PersonRef, Reference};

use world::{Check, Machine, NAME, Net, World};

fn me() -> PersonRef {
    PersonRef {
        id: Reference::parse("urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e01").unwrap(),
        art: PersonArt::Person,
        abzug: None,
    }
}

fn run(
    world: &World,
    offers: Arc<dyn Offers>,
    actor: impl ActorOfConnection + 'static,
    test: impl AsyncFnOnce(Box<dyn Dispatch>),
) {
    let dir = tempfile::tempdir().unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    tokio::task::LocalSet::new().block_on(&rt, async {
        let options = OpenOptions::default().with_owner(me());
        let store = TursoStore::open_with(dir.path().join("p.db"), options)
            .await
            .unwrap();
        let shelf = Shelf::new(ShelfLimits::default());
        let mut fetch: Registry<dyn Fetch> = Registry::new();
        fetch.register(Box::new(Net(world.clone()))).unwrap();
        let mut verifiers: Registry<dyn Verifier> = Registry::new();
        verifiers.register(Box::new(Check)).unwrap();
        let desk = Desk::new(DeskParts {
            records: Records::new(Arc::new(store)),
            offers,
            systems: vec![Arc::new(Machine::new(world, &shelf))],
            fetch,
            verifiers: Arc::new(verifiers),
            shelf,
            folder: dir.path().to_owned(),
        })
        .unwrap();
        let start = Start::new(dir.path().join("data"), actor).with_owner(me());
        let core = Handled::new(PackagesCore::new(desk, me(), start.underway())).unwrap();
        let door = Guarded::new(core, start.ports().unwrap());
        let caller = Caller::new(own_user_id().unwrap(), None);
        let seat = door.ports().seat(&caller, None).map(Rc::new);
        test(Box::new(door.linked(seat))).await;
    });
}

fn person(world: &World, test: impl AsyncFnOnce(Box<dyn Dispatch>)) {
    run(world, Arc::new(world.clone()), OsUserIsPerson, test);
}

fn command(key: &str, record: &str) -> Command {
    Command::new("Package", "Update", key).on(record)
}

async fn rows(link: &dyn Dispatch, scope: &str) -> Vec<RecordView> {
    let mut query = PageQuery::default();
    "rows@1.0.0".clone_into(&mut query.form);
    scope.clone_into(&mut query.scope);
    link.page("", query).await.unwrap().records
}

fn value<'a>(record: &'a RecordView, path: &str) -> &'a str {
    let found = record.values.iter().find(|v| v.path == path);
    found.map_or("", |v| v.text.as_str())
}

/// Sends a change and waits for its job: state and reason.
async fn job(link: &dyn Dispatch, key: &str) -> Result<(String, String), Refusal> {
    let answer = link.send(command(key, NAME)).await?;
    assert_eq!(answer.text, "started");
    Ok(ended(link, &answer.record).await)
}

async fn ended(link: &dyn Dispatch, id: &str) -> (String, String) {
    for _ in 0..500 {
        let all = rows(link, "job").await;
        let one = all.iter().find(|r| r.id == id).expect("the job is listed");
        if value(one, "state") != "running" {
            return (value(one, "state").into(), value(one, "reason").into());
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the job does not end");
}

fn done() -> (String, String) {
    ("done".into(), String::new())
}

#[test]
fn a_person_installs_updates_and_removes() {
    let world = World::new("1.0.0");
    person(&world, async |link| {
        let link = link.as_ref();
        assert_eq!(job(link, "package.install").await.unwrap(), done());
        let all = rows(link, "package").await;
        assert_eq!(value(&all[0], "state"), "installed");
        assert_eq!(value(&all[0], "version"), "1.0.0");
        let twice = link
            .send(command("package.install", NAME))
            .await
            .unwrap_err();
        assert_eq!(twice.detail, "already-installed");
        let same = link
            .send(command("package.update", NAME))
            .await
            .unwrap_err();
        assert_eq!(same.detail, "not-newer");
        "0.9.0".clone_into(&mut world.get().offered);
        let older = link
            .send(command("package.update", NAME))
            .await
            .unwrap_err();
        assert_eq!(older.detail, "not-newer");
        "2.0.0".clone_into(&mut world.get().offered);
        assert_eq!(job(link, "package.update").await.unwrap(), done());
        assert_eq!(job(link, "package.uninstall").await.unwrap(), done());
        assert!(rows(link, "package").await.is_empty());
    });
    assert_eq!(
        world.get().changes,
        ["install tool 1.0.0", "install tool 2.0.0", "remove tool"]
    );
}

#[test]
fn nothing_changes_while_it_runs_or_when_that_cannot_be_asked() {
    for answer in [Some("yes"), Some("unknown"), None] {
        let world = World::new("1.0.0");
        person(&world, async |link| {
            let link = link.as_ref();
            assert_eq!(job(link, "package.install").await.unwrap(), done());
            world.get().running = answer;
            "2.0.0".clone_into(&mut world.get().offered);
            for key in ["package.update", "package.uninstall"] {
                let refused = link.send(command(key, NAME)).await.unwrap_err();
                assert!(refused.detail.starts_with("running"), "{}", refused.detail);
            }
        });
        assert_eq!(world.get().changes, ["install tool 1.0.0"]);
    }
}

#[test]
fn a_program_started_during_the_download_is_not_replaced() {
    let world = World::new("1.0.0");
    person(&world, async |link| {
        let link = link.as_ref();
        assert_eq!(job(link, "package.install").await.unwrap(), done());
        "2.0.0".clone_into(&mut world.get().offered);
        world.get().started_meanwhile = true;
        let failed = job(link, "package.update").await.unwrap();
        assert_eq!(failed, ("failed".into(), "running".into()));
    });
    assert_eq!(world.get().changes, ["install tool 1.0.0"]);
}

fn failed(why: &str) -> (String, String) {
    ("failed".into(), why.into())
}

#[test]
fn an_unknown_system_state_is_never_installed_over() {
    let world = World::new("1.0.0");
    world.get().unknown = true;
    person(&world, async |link| {
        let refused = link
            .send(command("package.install", NAME))
            .await
            .unwrap_err();
        assert_eq!(refused.detail, "system-state-unknown");
        assert!(rows(link.as_ref(), "job").await.is_empty());
    });
    assert!(world.get().changes.is_empty());
    // The same, when it becomes unknown during the download.
    let world = World::new("1.0.0");
    world.get().unknown_meanwhile = true;
    person(&world, async |link| {
        let ended = job(link.as_ref(), "package.install").await.unwrap();
        assert_eq!(ended, failed("system-state-unknown"));
    });
    assert!(world.get().changes.is_empty());
}

#[test]
fn what_appeared_during_the_download_is_not_installed_over() {
    for version in ["0.1.0", "9.9p1"] {
        let world = World::new("1.0.0");
        world.get().installed_meanwhile = Some(version);
        person(&world, async |link| {
            let link = link.as_ref();
            let ended = job(link, "package.install").await.unwrap();
            assert_eq!(ended, failed("already-installed"));
            assert!(rows(link, "package").await.is_empty(), "never claimed");
        });
        assert!(world.get().changes.is_empty());
    }
}

#[test]
fn an_update_reads_the_installed_version_again_before_the_switch() {
    // Raised above, to the same, and to a text that cannot be ordered; then unknown.
    for (meanwhile, unknown, why) in [
        (Some("3.0.0"), false, "not-newer"),
        (Some("2.0.0"), false, "not-newer"),
        (Some("2.4"), false, "versions-not-ordered"),
        (None, true, "installed-version-unknown"),
    ] {
        let world = World::new("1.0.0");
        person(&world, async |link| {
            let link = link.as_ref();
            assert_eq!(job(link, "package.install").await.unwrap(), done());
            "2.0.0".clone_into(&mut world.get().offered);
            world.get().installed_meanwhile = meanwhile;
            world.get().unknown_meanwhile = unknown;
            assert_eq!(job(link, "package.update").await.unwrap(), failed(why));
        });
        assert_eq!(world.get().changes, ["install tool 1.0.0"], "{why}");
    }
}

#[test]
fn only_what_this_module_installed_is_removed() {
    let world = World::new("1.0.0");
    world.get().installed.insert(NAME.into(), "1.0.0".into());
    person(&world, async |link| {
        for key in ["package.uninstall", "package.update"] {
            let refused = link.send(command(key, NAME)).await.unwrap_err();
            assert_eq!(refused.detail, "not-installed-by-this-module");
        }
        let there = link
            .send(command("package.install", NAME))
            .await
            .unwrap_err();
        assert_eq!(there.detail, "already-installed");
    });
    assert!(world.get().changes.is_empty());
}

#[test]
fn a_catalog_that_changed_during_the_download_installs_nothing() {
    let world = World::new("1.0.0");
    // Read 1: the check of the command; 2: the job; 3: right before the command.
    world.get().changes_at = Some((3, "1.0.1"));
    person(&world, async |link| {
        let (state, why) = job(link.as_ref(), "package.install").await.unwrap();
        assert_eq!(state, "failed");
        assert!(why.starts_with("catalog-changed"), "{why}");
    });
    assert!(world.get().changes.is_empty());
}

#[test]
fn a_stopped_job_never_reaches_the_system() {
    let world = World::new("1.0.0");
    world.get().slow = true;
    person(&world, async |link| {
        let link = link.as_ref();
        let started = link.send(command("package.install", NAME)).await.unwrap();
        let second = link
            .send(command("package.install", NAME))
            .await
            .unwrap_err();
        assert_eq!(second.detail, "job-running");
        link.send(command("job.cancel", &started.record))
            .await
            .unwrap();
        assert_eq!(ended(link, &started.record).await.0, "cancelled");
        let gone = link.send(command("job.cancel", &started.record)).await;
        assert_eq!(gone.unwrap_err().status, 404);
    });
    assert!(world.get().changes.is_empty());
}

#[test]
fn what_is_not_built_or_not_asked_right_is_refused_without_a_job() {
    let world = World::new("1.0.0");
    run(&world, Arc::new(NoCatalog), OsUserIsPerson, async |link| {
        let refused = link
            .send(command("package.install", NAME))
            .await
            .unwrap_err();
        assert_eq!(refused.status, 501);
        assert!(refused.detail.starts_with("catalog-offer-unreachable"));
        assert!(rows(link.as_ref(), "job").await.is_empty());
    });
    world.get().requires = true;
    person(&world, async |link| {
        let needs = link
            .send(command("package.install", NAME))
            .await
            .unwrap_err();
        assert_eq!(needs.detail, "requires-not-resolved");
        for bad in [
            command("package.install", "../x"),
            command("package.install", NAME).arg("version", "1.0.0"),
        ] {
            assert_eq!(link.send(bad).await.unwrap_err().status, 400);
        }
    });
    assert!(world.get().changes.is_empty());
}

#[test]
fn a_bot_changes_nothing() {
    let world = World::new("1.0.0");
    run(&world, Arc::new(world.clone()), AllBots, async |link| {
        for key in [
            "package.install",
            "package.update",
            "package.uninstall",
            "job.cancel",
        ] {
            let refused = link.send(command(key, NAME)).await.unwrap_err();
            assert_eq!(refused.status, 403, "{key}: {}", refused.detail);
        }
    });
    assert!(world.get().changes.is_empty());
    assert_eq!(world.get().reads, 0);
}
