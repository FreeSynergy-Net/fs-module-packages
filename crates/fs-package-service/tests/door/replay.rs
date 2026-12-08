//! What a row offers, and that one step acts once.
//!
//! Pattern: black-box test through the door.

use fs_interfaces::module::StepRef;
use fs_interfaces::object::Command;

use crate::world::{NAME, World};
use crate::{command, done, ended, job, person, rows};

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
        let first = link.send(stepped("package.install", "1")).await.unwrap();
        assert_eq!(ended(link, &first.record).await, done());
        assert_eq!(job(link, "package.uninstall").await.unwrap(), done());
        // Removed since: the old step does not install again, it names its job.
        let again = link.send(stepped("package.install", "1")).await.unwrap();
        assert_eq!(
            (again.record, again.text.as_str()),
            (first.record, "repeated")
        );
        let second = link.send(stepped("package.install", "2")).await.unwrap();
        assert_eq!(ended(link, &second.record).await, done());
        // The step of the install for another request: refused, nothing removed.
        let other = link.send(stepped("package.uninstall", "2")).await;
        assert_eq!(other.unwrap_err().status, 422);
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
        assert_eq!(present, ["package.uninstall", "package.update"]);
        // Nothing to update where the system no longer has it.
        world.get().installed.clear();
        let gone = rows(link, "package").await.remove(0);
        assert_eq!(gone.may, ["package.uninstall"]);
        // An ended job cannot be stopped.
        assert!(rows(link, "job").await[0].may.is_empty());
    });
}
