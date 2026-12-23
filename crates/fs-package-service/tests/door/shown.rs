//! Rows of what the person is told before the yes: the page says why it cannot name what comes along, and the
//! install does exactly the set that was shown, or nothing.
//!
//! Pattern: black-box test over the pretended machine (`world`).

use fs_kernel_interfaces::module::RecordView;
use fs_kernel_interfaces::module::RevisionToken;
use fs_kernel_types::{BasicValue as _, Language, LanguageChain};

use crate::set::{DEP, sent, simple, untouched, world};
use crate::world::{NAME, Other, World};
use crate::{command, done, page, person, seen, value};

fn in_language(row: &RecordView, tag: &str) -> String {
    let reason = row.values.iter().find(|v| v.path == "reason").unwrap();
    let chain = LanguageChain::new(vec![Language::parse(tag).unwrap()]);
    let shown = reason.text_map.show(&chain);
    shown.value().map(|t| t.canonical()).unwrap_or_default()
}

/// What the page says of `world`, and that it offers no install.
fn blocked(world: &World) -> (String, String) {
    let mut said = None;
    person(world, async |link| {
        let row = page(link.as_ref()).await;
        assert!(row.may.is_empty(), "{:?}", row.may);
        assert!(row.values.iter().all(|v| v.path != "with"));
        assert_eq!(value(&row, "state"), "absent");
        assert_eq!(value(&row, "reason"), in_language(&row, "en"));
        said = Some((in_language(&row, "en"), in_language(&row, "de")));
    });
    untouched(world);
    said.unwrap()
}

#[test]
fn a_set_that_cannot_be_worked_out_is_said_on_the_page_and_not_offered() {
    let (en, de) = blocked(&world(&[("fs-module-nowhere", None)], Vec::new()));
    assert!(en.contains("fs-module-nowhere"), "{en}");
    assert!(en.starts_with("The catalog does not offer"), "{en}");
    assert!(de.contains("wird gebraucht"), "{de}");

    let old = simple();
    old.get().installed.insert(DEP.into(), "1.0.0".into());
    old.get().wants = vec![(DEP, Some("2.0.0"))];
    let (en, _) = blocked(&old);
    assert!(en.starts_with("Update"), "{en}");

    let blind = World::new("1.0.0");
    blind.get().requires = true;
    let (en, de) = blocked(&blind);
    assert_eq!(en, "What this package needs is not known.");
    assert_eq!(de, "Es ist nicht bekannt, was dieses Paket braucht.");
}

#[test]
fn nothing_comes_along_is_neither_a_set_nor_a_reason() {
    let world = World::new("1.0.0");
    person(&world, async |link| {
        let row = page(link.as_ref()).await;
        assert_eq!(row.may, ["package.install"]);
        assert!(
            row.values
                .iter()
                .all(|v| v.path != "with" && v.path != "reason")
        );
    });
}

#[test]
fn the_revision_of_the_page_sent_back_installs_that_set() {
    let world = world(
        &[("fs-module-a", None), (DEP, None)],
        vec![
            ("fs-module-a", Other::component("1.0.0")),
            (DEP, Other::component("2.0.0")),
        ],
    );
    person(&world, async |link| {
        let link = link.as_ref();
        let install = seen(link, command("package.install", NAME)).await;
        assert_eq!(sent(link, install).await, done());
    });
    assert_eq!(world.get().runs.len(), 1);
}

/// The row of a package that needs nothing has a revision too, or a host refuses to send its install at all.
#[test]
fn the_row_of_a_package_without_requirements_has_a_revision() {
    let world = World::new("1.0.0");
    person(&world, async |link| {
        assert!(page(link.as_ref()).await.revision.is_some());
    });
}

fn changed() -> (String, String) {
    ("refused".to_owned(), "set-changed".to_owned())
}

#[test]
fn an_install_that_does_not_say_what_was_seen_installs_nothing() {
    for world in [simple(), World::new("1.0.0")] {
        person(&world, async |link| {
            let link = link.as_ref();
            let mut install = command("package.install", NAME);
            assert_eq!(sent(link, install.clone()).await, changed());
            install.what.expect = RevisionToken::from_wire_text(&"0".repeat(64));
            assert_eq!(sent(link, install).await, changed());
        });
        assert_eq!(world.get().asked, 0);
        untouched(&world);
    }
}

#[test]
fn another_release_than_the_one_shown_installs_nothing() {
    let world = World::new("1.0.0");
    person(&world, async |link| {
        let link = link.as_ref();
        let install = seen(link, command("package.install", NAME)).await;
        "1.0.1".clone_into(&mut world.get().offered);
        assert_eq!(sent(link, install).await, changed());
    });
    untouched(&world);
}

#[test]
fn only_an_install_takes_an_expectation() {
    let world = World::new("1.0.0");
    person(&world, async |link| {
        for key in ["package.update", "package.uninstall", "job.cancel"] {
            let mut asked = command(key, NAME);
            asked.what.expect = RevisionToken::from_wire_text(&"0".repeat(64));
            let refused = link.send(asked).await.unwrap_err();
            assert_eq!(refused.status().code(), 501, "{key}: {}", refused.detail());
        }
    });
}

#[test]
fn a_set_that_grows_after_the_check_installs_nothing() {
    let world = world(
        &[(DEP, None)],
        vec![
            (DEP, Other::component("2.0.0")),
            ("fs-module-late", Other::component("1.0.0")),
        ],
    );
    // Reads 1-2: the page (program, component); 3-4: the check; 5: the job reads the program again.
    world.get().wants_more_at = Some((5, "fs-module-late"));
    person(&world, async |link| {
        let link = link.as_ref();
        let install = seen(link, command("package.install", NAME)).await;
        let end = sent(link, install).await;
        assert_eq!(end, ("failed".to_owned(), "set-changed".to_owned()));
    });
    assert_eq!(world.get().asked, 0);
    untouched(&world);
}
