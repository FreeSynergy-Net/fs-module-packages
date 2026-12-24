//! What a row offers, and that one step acts once.
//!
//! Pattern: black-box test through the door.

use fs_kernel_interfaces::module::StepRef;
use fs_kernel_interfaces::object::Command;

use crate::world::{NAME, World};
use crate::{command, done, ended, job, person, rows, seen};

fn stepped(key: &str, step: &str) -> Command {
    let mut command = command(key, NAME);
    command.what.step = Some(StepRef::new("window-1", step));
    command
}

#[test]
fn a_repeated_step_does_not_install_twice() {
    let world = World::new("1.0.0");
    person(&world, async |link| {
        let link = link.as_ref();
        let first = link
            .send(seen(link, stepped("package.install", "1")).await)
            .await
            .unwrap();
        assert_eq!(ended(link, &first.record).await, done());
        assert_eq!(job(link, "package.uninstall").await.unwrap(), done());
        // Removed since: the old step does not install again, it names its job.
        let again = link
            .send(seen(link, stepped("package.install", "1")).await)
            .await
            .unwrap();
        assert_eq!(
            (again.record, again.text.as_str()),
            (first.record, "repeated")
        );
        let second = link
            .send(seen(link, stepped("package.install", "2")).await)
            .await
            .unwrap();
        assert_eq!(ended(link, &second.record).await, done());
        // The step of the install for another request: refused, nothing removed.
        let other = link.send(stepped("package.uninstall", "2")).await;
        assert_eq!(other.unwrap_err().status().code(), 422);
    });
    assert_eq!(
        world.get().changes,
        ["install tool 1.0.0", "remove tool", "install tool 1.0.0"]
    );
}

#[test]
fn a_row_says_what_is_offered_on_it() {
    let world = World::new("1.0.0");
    person(&world, async |link| {
        let link = link.as_ref();
        assert_eq!(job(link, "package.install").await.unwrap(), done());
        let mut present = rows(link, "package").await.remove(0).may;
        present.sort();
        // Up to date: there is no Update to press.
        assert_eq!(present, ["package.open", "package.uninstall"]);
        // A newer release is offered: the Update comes back.
        "2.0.0".clone_into(&mut world.get().offered);
        let mut newer = rows(link, "package").await.remove(0).may;
        newer.sort();
        assert_eq!(
            newer,
            ["package.open", "package.uninstall", "package.update"]
        );
        // The catalog lists an older release before the newest: the Update stays (the order of the list is not relied on).
        world.get().older_first = true;
        let mut odd = rows(link, "package").await.remove(0).may;
        odd.sort();
        assert_eq!(odd, ["package.open", "package.uninstall", "package.update"]);
        // Nothing to update where the system no longer has it.
        world.get().installed.clear();
        let gone = rows(link, "package").await.remove(0);
        assert_eq!(gone.may, ["package.uninstall"]);
        // An ended job cannot be stopped.
        assert!(rows(link, "job").await[0].may.is_empty());
    });
}

/// The one-package form for a name this module has no record of (never a 404, never an empty page).
pub(crate) async fn one(
    link: &dyn fs_kernel_interfaces::object::Dispatch,
    name: &str,
) -> fs_kernel_interfaces::module::RecordView {
    let mut query = fs_kernel_interfaces::module::PageQuery::default();
    "single-record@1.2.0".clone_into(&mut query.form);
    name.clone_into(&mut query.scope);
    link.page(&crate::world::kind_of("package"), query)
        .await
        .unwrap()
        .records
        .remove(0)
}

#[test]
fn an_absent_package_answers_absent_and_offers_install_only() {
    let world = World::new("1.0.0");
    person(&world, async |link| {
        let link = link.as_ref();
        let row = one(link, NAME).await;
        assert_eq!(crate::value(&row, "state"), "absent");
        assert_eq!(row.may, ["package.install"]);
        for key in ["package.update", "package.uninstall"] {
            let refused = link.send(command(key, NAME)).await.unwrap_err();
            assert_eq!(refused.detail(), "not-installed");
        }
        // The system has it but this module did not put it there: nothing is offered.
        world.get().installed.insert(NAME.into(), "1.0.0".into());
        let theirs = one(link, NAME).await;
        assert_eq!(crate::value(&theirs, "state"), "not-ours");
        assert!(theirs.may.is_empty());
    });
}
