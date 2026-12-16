//! Rows of what the person is told before the yes: the page says why it cannot name what comes along, and the
//! install does exactly the set that was shown, or nothing.
//!
//! Pattern: black-box test over the pretended machine (`world`).

use fs_interfaces::module::{PageQuery, RecordView};
use fs_interfaces::object::Dispatch;
use fs_types::{BasicValue as _, Language, LanguageChain};

use crate::set::{DEP, sent, simple, untouched, world, yes};
use crate::world::{NAME, Other, World};
use crate::{command, done, person, value};

async fn page(link: &dyn Dispatch) -> RecordView {
    let mut query = PageQuery::default();
    "single-record@1.2.0".clone_into(&mut query.form);
    NAME.clone_into(&mut query.scope);
    link.page("", query).await.unwrap().records.remove(0)
}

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
fn the_line_of_the_page_sent_back_installs_that_set() {
    let world = world(
        &[("fs-module-a", None), (DEP, None)],
        vec![
            ("fs-module-a", Other::component("1.0.0")),
            (DEP, Other::component("2.0.0")),
        ],
    );
    person(&world, async |link| {
        let link = link.as_ref();
        let row = page(link).await;
        let back = command("package.install", NAME).arg("with", value(&row, "with"));
        assert_eq!(sent(link, back).await, done());
    });
    assert_eq!(world.get().runs.len(), 1);
}

#[test]
fn another_set_than_the_one_shown_installs_nothing() {
    let changed = ("refused".to_owned(), "set-changed".to_owned());
    let world = simple();
    person(&world, async |link| {
        let link = link.as_ref();
        let install = || command("package.install", NAME);
        // Nothing said, nothing shown: a component is never installed unseen.
        assert_eq!(sent(link, install()).await, changed);
        for line in ["", "fs-module-other", "fs-module-dep, fs-module-other"] {
            assert_eq!(sent(link, install().arg("with", line)).await, changed);
        }
        for bad in [
            install().arg("with", "../x"),
            install().arg("with", DEP).arg("with", DEP),
        ] {
            assert_eq!(link.send(bad).await.unwrap_err().status, 400);
        }
    });
    assert_eq!(world.get().asked, 0);
    untouched(&world);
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
    let shown = command("package.install", NAME).arg("with", DEP);
    // Read 1: the check; 2: its component; 3: the job reads the program again.
    world.get().wants_more_at = Some((3, "fs-module-late"));
    person(&world, async |link| {
        let end = sent(link.as_ref(), shown.clone()).await;
        assert_eq!(end, ("failed".to_owned(), "set-changed".to_owned()));
    });
    assert_eq!(world.get().asked, 0);
    untouched(&world);
    // the helper of the other rows sends what a page of this catalog would show
    assert_eq!(yes(&world).what.args.len(), 1);
}
