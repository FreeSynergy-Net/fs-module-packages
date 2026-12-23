//! The field `source` of the package rows: the source a record names; a package installed outside has none.
//!
//! Pattern: black-box test over the pretended machine (`world`).

use crate::set::{world, yes};
use crate::world::{NAME, Other};
use crate::{done, person, rows, value};

const OUTSIDE: &str = "fs-module-outside";

#[test]
fn a_record_names_its_source_and_a_not_ours_row_has_none_but_the_offer() {
    let world = world(&[], vec![(OUTSIDE, Other::component("2.5.0"))]);
    world.get().installed.insert(OUTSIDE.into(), "2.5.0".into());
    person(&world, async |link| {
        let link = link.as_ref();
        assert_eq!(yes(link).await, done());
        let all = rows(link, "package").await;
        let ids: Vec<&str> = all.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, [NAME, OUTSIDE]);
        assert_eq!(value(&all[0], "source"), "reference");
        assert!(all[1].values.iter().all(|v| v.path != "source"));
        assert_eq!(value(&all[1], "offered-by"), "reference");
    });
}
