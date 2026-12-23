//! The module through its door, over a pretended machine.
//!
//! Pattern: black-box test; the store is the real one in a folder of the test.
#![cfg(unix)]
#![allow(clippy::result_large_err)] // `Refusal` is the refusal type of the contract
#![allow(clippy::assert_is_empty)] // newer lint; the plain form says what is meant

mod adopt;
mod harness;
mod meanwhile;
mod needs;
mod open;
pub mod replay;
mod set;
mod set_job;
mod set_needs;
mod shelf_empty;
mod shown;
mod source_field;
mod world;

use std::rc::Rc;
use std::time::Duration;

use fs_kernel_interfaces::module::{PageQuery, RecordView, Refusal};
use fs_kernel_interfaces::object::Keyed as _;
use fs_kernel_interfaces::object::Router;
use fs_kernel_interfaces::object::{Command, Dispatch};
use fs_kernel_types::{BasicValue as _, PersonArt, PersonRef, Reference};
use fs_package_service::offers_of;
use fs_rpc::{AllBots, OsUserIsPerson};

use harness::run;
use world::{NAME, World, command_of, kind_of};

fn me() -> PersonRef {
    PersonRef {
        id: Reference::parse("urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e01").unwrap(),
        art: PersonArt::Person,
        abzug: None,
    }
}

fn person(world: &World, test: impl AsyncFnOnce(Box<dyn Dispatch>)) {
    run(world, Rc::new(world.clone()), OsUserIsPerson, test);
}

fn command(key: &str, record: &str) -> Command {
    command_of("Package", key).on(record)
}

async fn rows(link: &dyn Dispatch, scope: &str) -> Vec<RecordView> {
    let mut query = PageQuery::default();
    "rows@1.1.0".clone_into(&mut query.form);
    scope.clone_into(&mut query.scope);
    link.page(&kind_of(scope), query).await.unwrap().records
}

fn value<'a>(record: &'a RecordView, path: &str) -> &'a str {
    let found = record.values.iter().find(|v| v.path == path);
    found.map_or("", |v| v.text.as_str())
}

/// The page of the one package.
async fn page(link: &dyn Dispatch) -> RecordView {
    let mut query = PageQuery::default();
    "single-record@1.2.0".clone_into(&mut query.form);
    NAME.clone_into(&mut query.scope);
    link.page(&kind_of("package"), query)
        .await
        .unwrap()
        .records
        .remove(0)
}

/// `command` as a host sends it after the yes: with the revision of the row it shows now.
async fn seen(link: &dyn Dispatch, mut command: Command) -> Command {
    let row = page(link).await;
    command.what.expect = row.revision;
    command
}

/// Sends a change and waits for its job: state and reason.
async fn job(link: &dyn Dispatch, key: &str) -> Result<(String, String), Refusal> {
    let mut asked = command(key, NAME);
    if key == "package.install" {
        asked = seen(link, asked).await;
    }
    let answer = link.send(asked).await?;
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
        assert_eq!(twice.detail(), "already-installed");
        let same = link
            .send(command("package.update", NAME))
            .await
            .unwrap_err();
        assert_eq!(same.detail(), "refused no-downgrade not-newer");
        "0.9.0".clone_into(&mut world.get().offered);
        let older = link
            .send(command("package.update", NAME))
            .await
            .unwrap_err();
        assert_eq!(older.detail(), "refused no-downgrade not-newer");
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
                assert!(
                    refused.detail().starts_with("running"),
                    "{}",
                    refused.detail()
                );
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
fn only_what_this_module_installed_is_removed() {
    let world = World::new("1.0.0");
    world.get().installed.insert(NAME.into(), "1.0.0".into());
    person(&world, async |link| {
        // installed outside, origin not proven: uninstall has no record; update says it is another source
        for (key, why) in [
            ("package.uninstall", "not-installed"),
            ("package.update", "other-source"),
        ] {
            let refused = link.send(command(key, NAME)).await.unwrap_err();
            assert_eq!(refused.detail(), why);
        }
        let there = link
            .send(command("package.install", NAME))
            .await
            .unwrap_err();
        assert_eq!(there.detail(), "already-installed");
    });
    assert!(world.get().changes.is_empty());
}

#[test]
fn a_catalog_that_changed_during_the_download_installs_nothing() {
    let world = World::new("1.0.0");
    // Read 1: the page; 2: the check of the command; 3: the job; 4: right before the command.
    world.get().changes_at = Some((4, "1.0.1"));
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
        let install = seen(link, command("package.install", NAME)).await;
        let started = link.send(install).await.unwrap();
        let twice = seen(link, command("package.install", NAME)).await;
        let second = link.send(twice).await.unwrap_err();
        assert_eq!(second.detail(), "job-running");
        link.send(command("job.cancel", &started.record))
            .await
            .unwrap();
        assert_eq!(ended(link, &started.record).await.0, "cancelled");
        let gone = link.send(command("job.cancel", &started.record)).await;
        assert_eq!(gone.unwrap_err().status().code(), 404);
    });
    assert!(world.get().changes.is_empty());
}

#[test]
fn what_is_not_built_or_not_asked_right_is_refused_without_a_job() {
    let world = World::new("1.0.0");
    let nothing = offers_of(Rc::new(Router::new()));
    run(&world, nothing, OsUserIsPerson, async |link| {
        let refused = link
            .send(command("package.install", NAME))
            .await
            .unwrap_err();
        assert_eq!(refused.status().code(), 501);
        // The door keeps only word and status of a server-side refusal (fs-rpc 0.6.1); the reason goes to its log.
        assert_eq!(refused.kind().key(), "unsupported");
        assert!(rows(link.as_ref(), "job").await.is_empty());
    });
    world.get().requires = true;
    person(&world, async |link| {
        let needs = link
            .send(command("package.install", NAME))
            .await
            .unwrap_err();
        assert_eq!(needs.detail(), "requires-not-resolved");
        for bad in [
            command("package.install", "../x"),
            command("package.install", NAME).arg("version", "1.0.0"),
        ] {
            assert_eq!(link.send(bad).await.unwrap_err().status().code(), 400);
        }
    });
    assert!(world.get().changes.is_empty());
}

#[test]
fn a_bot_changes_nothing() {
    let world = World::new("1.0.0");
    run(&world, Rc::new(world.clone()), AllBots, async |link| {
        for key in [
            "package.install",
            "package.update",
            "package.uninstall",
            "job.cancel",
        ] {
            let refused = link.send(command(key, NAME)).await.unwrap_err();
            assert_eq!(refused.status().code(), 403, "{key}: {}", refused.detail());
        }
    });
    assert!(world.get().changes.is_empty());
    assert_eq!(world.get().reads, 0);
}
