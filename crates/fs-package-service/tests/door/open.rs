//! `package.open`: the module decides from what the OS object found, the host starts what it answers.
//!
//! Pattern: black-box test over the pretended machine.

use super::world::{NAME, World};
use super::{command, done, job, person};

#[test]
fn an_installed_package_answers_the_program_the_system_found() {
    let world = World::new("1.0.0");
    person(&world, async |link| {
        let link = link.as_ref();
        assert_eq!(job(link, "package.install").await.unwrap(), done());
        world.get().launch = Some("launch /usr/bin/fs-tool");
        let said = link.send(command("package.open", NAME)).await.unwrap();
        assert_eq!(said.text, "launch /usr/bin/fs-tool");
        assert_eq!(said.record, NAME);
    });
}

#[test]
fn nothing_found_or_a_package_without_a_record_is_refused() {
    let world = World::new("1.0.0");
    person(&world, async |link| {
        let link = link.as_ref();
        // not installed by this module: no record
        let absent = link.send(command("package.open", NAME)).await.unwrap_err();
        assert!(
            absent.detail().contains("not-installed"),
            "{}",
            absent.detail()
        );
        assert_eq!(job(link, "package.install").await.unwrap(), done());
        let none = link.send(command("package.open", NAME)).await.unwrap_err();
        assert!(none.detail().contains("no-launchable"), "{}", none.detail());
    });
}

#[test]
fn an_answer_that_is_no_clean_absolute_path_is_never_passed_on() {
    let world = World::new("1.0.0");
    person(&world, async |link| {
        let link = link.as_ref();
        assert_eq!(job(link, "package.install").await.unwrap(), done());
        for bad in [
            "launch fs-tool",
            "launch /usr/../bin/sh",
            "launch /usr/bin/a\nb",
            "run /usr/bin/fs-tool",
        ] {
            world.get().launch = Some(bad);
            let refused = link.send(command("package.open", NAME)).await.unwrap_err();
            assert!(refused.detail().contains("no-launchable"), "{bad}");
        }
    });
}

/// The list says only what the command does: a row of a package the system has outside this module offers Open and
/// nothing else, and Open, Update and Remove answer as the row says; a row of an own record offers what works.
#[test]
fn a_row_offers_exactly_what_its_commands_do() {
    let world = World::new("1.0.0");
    person(&world, async |link| {
        let link = link.as_ref();
        let all = ["package.update", "package.uninstall", "package.open"];
        world.get().installed.insert(NAME.into(), "1.0.0".into());
        world.get().launch = Some("launch /usr/bin/fs-tool");
        let theirs = crate::rows(link, "package").await.remove(0);
        assert_eq!(crate::value(&theirs, "state"), "not-ours");
        assert_eq!(theirs.may, ["package.open"]);
        assert!(
            !crate::value(&theirs, "reason").is_empty()
                || theirs.values.iter().any(|v| v.path == "why")
        );
        for key in all {
            let said = link.send(command(key, NAME)).await;
            assert_eq!(said.is_ok(), theirs.may.iter().any(|m| m == key), "{key}");
        }
        // a package this module installed: every command of its row is not refused for want of a record
        world.get().installed.clear();
        assert_eq!(job(link, "package.install").await.unwrap(), done());
        let own = crate::rows(link, "package").await.remove(0);
        assert_eq!(crate::value(&own, "state"), "installed");
        for key in ["package.open", "package.uninstall"] {
            assert!(own.may.iter().any(|m| m == key), "{key}");
        }
        assert!(
            !own.may.iter().any(|m| m == "package.update"),
            "up to date: no Update"
        );
        "2.0.0".clone_into(&mut world.get().offered);
        let newer = crate::rows(link, "package").await.remove(0);
        assert!(newer.may.iter().any(|m| m == "package.update"));
        let said = link.send(command("package.open", NAME)).await;
        assert!(said.is_ok());
    });
}
