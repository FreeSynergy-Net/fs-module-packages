//! Rows of what the FILES of a set require: versions, capabilities and what the catalog did not say.
//!
//! Pattern: black-box test over the pretended machine (`world`).

use crate::set::{DEP, install, simple, untouched, world};
use crate::world::Other;
use crate::{done, failed};

#[test]
fn a_need_only_the_file_names_is_refused() {
    let mut dep = Other::component("2.0.0");
    dep.needs = vec!["fs-module-hidden"];
    let world = world(&[(DEP, None)], vec![(DEP, dep)]);
    let (state, why) = install(&world);
    assert_eq!(state, "failed");
    assert!(why.ends_with("needs fs-module-hidden"), "{why}");
    untouched(&world);
}

#[test]
fn a_version_the_file_asks_for_is_compared() {
    // installed, but older than the file of the program asks for
    let old = simple();
    old.get().needs = vec!["fs-module-person >= 0.8"];
    old.get()
        .installed
        .insert("fs-module-person".into(), "0.7.0".into());
    assert_eq!(install(&old), failed("needs-newer fs-module-person"));
    untouched(&old);

    // the file of the set is older than the program's file asks for
    let low = simple();
    low.get().needs = vec!["fs-module-dep >= 2.1"];
    assert_eq!(install(&low), failed("needs fs-module-dep"));
    untouched(&low);

    let rich = simple();
    rich.get().needs = vec!["(fs-module-x if fs-module-dep)"];
    assert_eq!(
        install(&rich),
        failed("needs-rich (fs-module-x if fs-module-dep)")
    );
    untouched(&rich);
}

/// The capability our modules require: provided by the starter, with a version.
#[test]
fn a_capability_that_is_installed_or_in_the_set_counts_with_its_version() {
    let with = |provided: &[&'static str], in_set: &[&'static str]| {
        let mut dep = Other::component("2.0.0");
        dep.needs = vec!["freesynergy-form-source >= 2"];
        dep.provides = in_set.to_vec();
        let world = world(&[(DEP, None)], vec![(DEP, dep)]);
        world.get().provided = provided.to_vec();
        world
    };
    assert_eq!(
        install(&with(&["freesynergy-form-source = 2"], &[])),
        done()
    );
    assert_eq!(
        install(&with(&[], &["freesynergy-form-source = 2"])),
        done()
    );
    let old = with(&["freesynergy-form-source = 1"], &[]);
    assert_eq!(install(&old), failed("needs-newer freesynergy-form-source"));
    untouched(&old);
    let none = with(&[], &[]);
    assert_eq!(install(&none), failed("needs freesynergy-form-source"));
    untouched(&none);
    let unversioned = with(&["freesynergy-form-source"], &[]);
    assert_eq!(
        install(&unversioned),
        failed("requires-unknown freesynergy-form-source")
    );
    untouched(&unversioned);
}

/// Not an entry of any catalog: it comes with the installer, and it counts when the system has it.
#[test]
fn the_filesystem_package_counts_when_the_system_has_it() {
    let there = simple();
    there.get().needs = vec!["freesynergy-filesystem"];
    there
        .get()
        .installed
        .insert("freesynergy-filesystem".into(), "0.0.18".into());
    assert_eq!(install(&there), done());

    let gone = simple();
    gone.get().needs = vec!["freesynergy-filesystem"];
    assert_eq!(install(&gone), failed("needs freesynergy-filesystem"));
    untouched(&gone);
}
