//! Rows of an install that brings other packages along: one run for all, and nothing at all when any of them is not
//! as it must be.
//!
//! Pattern: black-box test over the pretended machine (`world`).

use std::rc::Rc;
use std::time::Duration;

use fs_interfaces::module::PageQuery;
use fs_interfaces::object::{Command, Dispatch};
use fs_rpc::OsUserIsPerson;

use crate::world::{NAME, Other, Want, World};
use crate::{command, connections, done, ended, failed, job, person, rows, value};

pub const DEP: &str = "fs-module-dep";

/// A catalog whose program requires `wants`, with these other entries.
pub fn world(wants: &[Want], others: Vec<(&'static str, Other)>) -> World {
    let world = World::new("1.0.0");
    world.get().wants = wants.to_vec();
    world.get().others = others.into_iter().collect();
    world
}

pub fn simple() -> World {
    world(&[(DEP, None)], vec![(DEP, Other::component("2.0.0"))])
}

/// The install as a host sends it after the yes: with what the page showed, here every other entry of the pretended
/// catalog that the machine does not have.
pub fn yes(world: &World) -> Command {
    let state = world.get();
    let shown: Vec<&str> = state
        .others
        .keys()
        .copied()
        .filter(|name| !state.installed.contains_key(*name))
        .collect();
    command("package.install", NAME).arg("with", &shown.join(", "))
}

/// Sends an install and waits for its job; the refusal before the job reads as `refused`.
pub async fn sent(link: &dyn Dispatch, command: Command) -> (String, String) {
    match link.send(command).await {
        Ok(answer) => ended(link, &answer.record).await,
        Err(refused) => ("refused".into(), refused.detail),
    }
}

/// How an install ends: the refusal before the job, or the state and reason of the job.
pub fn install(world: &World) -> (String, String) {
    let yes = yes(world);
    let mut end = None;
    person(world, async |link| {
        end = Some(sent(link.as_ref(), yes.clone()).await);
    });
    end.unwrap()
}

/// Nothing was run, and nothing of the system changed.
pub fn untouched(world: &World) {
    let state = world.get();
    assert!(state.runs.is_empty(), "{:?}", state.runs);
    assert!(state.changes.is_empty(), "{:?}", state.changes);
}

/// The install is refused with `why` before a file is read, and nothing changes.
fn refused(world: &World, why: &str) {
    assert_eq!(install(world), ("refused".into(), why.into()));
    assert_eq!(world.get().asked, 0, "no file was read");
    untouched(world);
}

#[test]
fn two_files_are_one_run_and_both_are_recorded() {
    let world = simple();
    person(&world, async |link| {
        let link = link.as_ref();
        let mut query = PageQuery::default();
        "single-record@1.2.0".clone_into(&mut query.form);
        NAME.clone_into(&mut query.scope);
        let page = link.page("", query).await.unwrap().records;
        assert_eq!(value(&page[0], "with"), DEP, "named before the yes");

        assert_eq!(sent(link, yes(&world)).await, done());
        assert_eq!(value(&rows(link, "job").await[0], "with"), DEP);
        assert_eq!(rows(link, "package").await.len(), 2);
        // the program itself may go; its component may then follow
        let gone = link.send(command("package.uninstall", NAME)).await.unwrap();
        assert_eq!(ended(link, &gone.record).await, done());
        let next = link.send(command("package.uninstall", DEP)).await.unwrap();
        assert_eq!(ended(link, &next.record).await, done());
    });
    let state = world.get();
    assert_eq!(state.runs, [vec![NAME.to_owned(), DEP.to_owned()]]);
    assert_eq!(state.asked, 2);
}

#[test]
fn a_component_that_a_program_needs_is_not_removed() {
    let world = simple();
    person(&world, async |link| {
        let link = link.as_ref();
        assert_eq!(sent(link, yes(&world)).await, done());
        let refused = link.send(command("package.uninstall", DEP)).await;
        assert_eq!(refused.unwrap_err().detail, "needed-by tool");
    });
    assert!(world.get().installed.contains_key(DEP));
}

#[test]
fn one_bad_signature_reads_no_file_and_runs_nothing() {
    let world = simple();
    world.get().bad_signature_of = Some(DEP);
    let (state, why) = install(&world);
    assert_eq!(state, "failed", "{why}");
    assert_eq!(world.get().asked, 0);
    untouched(&world);
}

#[test]
fn what_cannot_come_along_is_named_before_any_download() {
    let unknown = world(&[("fs-module-nowhere", None)], Vec::new());
    refused(
        &unknown,
        "required-not-found fs-module-nowhere catalog-offer-unknown",
    );

    let mut elsewhere = Other::component("2.0.0");
    elsewhere.elsewhere = true;
    refused(
        &world(&[(DEP, None)], vec![(DEP, elsewhere)]),
        "required-not-found fs-module-dep catalog-offer-unknown",
    );

    let mut program = Other::component("2.0.0");
    program.kind = "program";
    refused(
        &world(&[(DEP, None)], vec![(DEP, program)]),
        "required-other-kind fs-module-dep",
    );

    let mut bare = Other::component("2.0.0");
    bare.no_file = true;
    let bare = world(&[(DEP, None)], vec![(DEP, bare)]);
    let (_, why) = install(&bare);
    assert!(
        why.starts_with("required-not-offered fs-module-dep"),
        "{why}"
    );
    untouched(&bare);

    refused(
        &world(
            &[(DEP, Some("3.0.0"))],
            vec![(DEP, Other::component("2.0.0"))],
        ),
        "required-not-offered fs-module-dep",
    );
}

#[test]
fn a_cycle_takes_each_package_once() {
    let world = world(
        &[("fs-module-a", None)],
        vec![
            (
                "fs-module-a",
                Other::component("1.0.0").wanting(&[("fs-module-b", None)]),
            ),
            (
                "fs-module-b",
                Other::component("1.0.0").wanting(&[("fs-module-a", None), (NAME, None)]),
            ),
        ],
    );
    assert_eq!(install(&world), done());
    assert_eq!(world.get().runs, [vec![NAME, "fs-module-a", "fs-module-b"]]);
}

#[test]
fn a_chain_longer_than_the_set_is_refused() {
    const CHAIN: [&str; 9] = [
        "fs-a", "fs-b", "fs-c", "fs-d", "fs-e", "fs-f", "fs-g", "fs-h", "fs-i",
    ];
    let others = CHAIN.iter().enumerate().map(|(at, name)| {
        let next: Vec<Want> = CHAIN.get(at + 1).map(|n| (*n, None)).into_iter().collect();
        (*name, Other::component("1.0.0").wanting(&next))
    });
    refused(
        &world(&[("fs-a", None)], others.collect()),
        "too-many-required fs-h",
    );
}

#[test]
fn what_is_there_is_left_alone_and_what_is_too_old_is_named() {
    let fits = simple();
    fits.get().installed.insert(DEP.into(), "2.5.0".into());
    assert_eq!(install(&fits), done());
    assert_eq!(fits.get().runs, [vec![NAME.to_owned()]]);

    let old = world(
        &[(DEP, Some("2.0.0"))],
        vec![(DEP, Other::component("2.0.0"))],
    );
    old.get().installed.insert(DEP.into(), "1.0.0".into());
    refused(&old, "needs-newer fs-module-dep");

    let blind = simple();
    blind.get().unknown = true;
    let (_, why) = install(&blind);
    assert!(why.starts_with("system-state-unknown"), "{why}");
    untouched(&blind);
}

#[test]
fn needs_that_change_while_downloading_install_nothing() {
    let world = simple();
    // Read 1: the check; 2: its component; 3: the job; 4: its component; 5: right before the run.
    world.get().wants_more_at = Some((5, "fs-module-late"));
    assert_eq!(install(&world), failed("catalog-changed"));
    untouched(&world);
}

#[test]
fn an_update_that_needs_other_packages_is_refused() {
    let world = World::new("1.0.0");
    person(&world, async |link| {
        let link = link.as_ref();
        assert_eq!(job(link, "package.install").await.unwrap(), done());
        "2.0.0".clone_into(&mut world.get().offered);
        world.get().wants = vec![(DEP, None)];
        let refused = link.send(command("package.update", NAME)).await;
        assert_eq!(refused.unwrap_err().detail, "update-with-requirements");
    });
    assert_eq!(world.get().changes, ["install tool 1.0.0"]);
}

#[test]
fn a_connection_that_ends_between_the_notes_and_the_commit_changes_nothing() {
    let world = simple();
    world.get().hold_commit = true;
    connections(
        &world,
        Rc::new(world.clone()),
        OsUserIsPerson,
        async |connect| {
            let asking: Box<dyn Dispatch> = connect();
            let started = asking.send(yes(&world)).await.unwrap();
            while !world.get().committing {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            drop(asking);
            world.get().hold_commit = false;
            let (state, why) = ended(connect().as_ref(), &started.record).await;
            assert_eq!(state, "failed", "{why}");
            assert!(why.contains("no-connection"), "{why}");
        },
    );
    untouched(&world);
}
