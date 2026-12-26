//! Floor rows of the rules around several packages and the way back (commit, put back, downgrade, kept versions), over the pretended
//! package system of `native_world`. Moved from `fs-lib-package-command` (24.12.2026).
//!
//! Pattern: Test (rows over `Native`, and the kit rows K14 and K15 with their mutants) with the pretended package system of `native_world`.

#![cfg(feature = "kit")]

mod native_world;

use fs_kernel_types::contract_name::CheckedName;
use fs_module_packages_system::{Order, OsRefusalKind, PackageSystemName, Version};
use native_world::*;

#[test]
fn several_packages_reach_the_system_in_one_run_or_one_by_one() {
    for at_once in [true, false] {
        let (native, world) = bench();
        world.0.lock().unwrap().at_once = at_once;
        let (tasks, sample) = (name("tasks"), name("sample"));
        let (a, b) = (staged("tasks|1.0.0"), staged("sample|2.0.0"));
        let orders = [
            Order::new(&tasks, ONE, &a, ""),
            Order::new(&sample, TWO, &b, ""),
        ];
        assert_eq!(
            native.commit(&orders, &agrees()).unwrap(),
            "tasks=1.0.0 sample=2.0.0"
        );
        let w = world.0.lock().unwrap();
        assert_eq!(w.together_runs, usize::from(at_once));
        assert_eq!(w.waiting, 0);
    }
}

#[test]
fn a_commit_that_does_not_arrive_puts_back_what_was_switched() {
    let (native, world) = bench();
    world.0.lock().unwrap().fail_after = Some(1);
    let (tasks, sample) = (name("tasks"), name("sample"));
    let (a, b) = (staged("tasks|1.0.0"), staged("sample|2.0.0"));
    let orders = [
        Order::new(&tasks, ONE, &a, ""),
        Order::new(&sample, TWO, &b, ""),
    ];
    let told = native.commit(&orders, &agrees()).unwrap_err();
    assert_eq!(told.detail(), "boom");
    assert!(world.0.lock().unwrap().installed.is_empty());
    assert_eq!(native.replaced(&tasks), None);
}

#[test]
fn a_withdrawal_before_the_commit_switches_nothing() {
    let (native, world) = bench();
    let tasks = name("tasks");
    let a = staged("tasks|1.0.0");
    a.withdraw();
    let told = native
        .commit(&[Order::new(&tasks, ONE, &a, "")], &agrees())
        .unwrap_err();
    assert_eq!(told.kind(), OsRefusalKind::Cancelled);
    assert_eq!(world.0.lock().unwrap().installs, 0);
}

#[test]
fn k14_a_dropped_prepared_file_leaves_nothing_behind() {
    use fs_module_packages_system::kit::check_prepared_drop;
    let (_, system) = bench();
    let waiting = || system.0.lock().unwrap().waiting;
    assert_eq!(
        check_prepared_drop(&system, &waiting, &name("tasks"), b"tasks|1.0.0"),
        Vec::<&str>::new()
    );
    // a mutant that keeps the file after the drop is caught
    let (_, leaky) = bench();
    leaky.0.lock().unwrap().leaky = true;
    let kept = || leaky.0.lock().unwrap().waiting;
    assert_ne!(
        check_prepared_drop(&leaky, &kept, &name("tasks"), b"tasks|1.0.0"),
        Vec::<&str>::new()
    );
}

#[test]
fn a_failed_run_never_ends_on_an_older_kept_version() {
    let (native, world) = bench();
    let tasks = name("tasks");
    {
        let mut w = world.0.lock().unwrap();
        w.installed.insert("tasks".into(), TWO);
        w.kept = vec![ONE];
        w.fail = true;
        w.half = Some(ONE);
    }
    let (a, b) = (staged("tasks|3.0.0"), staged("sample|1.0.0"));
    let sample = name("sample");
    let orders = [
        Order::new(&tasks, Version::new(3, 0, 0), &a, ""),
        Order::new(&sample, ONE, &b, ""),
    ];
    assert!(native.commit(&orders, &agrees()).is_err());
    world.0.lock().unwrap().fail = true;
    assert!(native.place(&orders[0], &agrees()).is_err());
    assert_eq!(world.0.lock().unwrap().downgrades, 0);
}

#[test]
fn a_downgrade_is_the_persons_word_and_only_to_a_kept_version() {
    let (native, world) = bench();
    let tasks = name("tasks");
    world
        .0
        .lock()
        .unwrap()
        .installed
        .insert("tasks".into(), TWO);
    world.0.lock().unwrap().kept = vec![ONE];
    let told = native
        .downgrade(&tasks, &Version::new(0, 9, 0), &agrees())
        .unwrap_err();
    assert_eq!(told.kind(), OsRefusalKind::NotFound);
    assert_eq!(world.0.lock().unwrap().downgrades, 0);
    native.downgrade(&tasks, &ONE, &agrees()).unwrap();
    assert_eq!(world.0.lock().unwrap().installed.get("tasks"), Some(&ONE));
}

#[test]
fn k15_a_system_that_overrides_nothing_fails_closed() {
    use fs_module_packages_system::kit::{FakePackageSystem, check_switching_defaults};
    let quiet = FakePackageSystem::new(PackageSystemName::parse("rpm").unwrap(), &[]);
    assert_eq!(
        check_switching_defaults(&quiet, &name("tasks"), &agrees()),
        Vec::<&str>::new()
    );
    // a kind that keeps versions answers differently, so the row is red for it (it must override the row's premise)
    let (_, keeps) = bench();
    keeps.0.lock().unwrap().kept = vec![ONE];
    assert_ne!(
        check_switching_defaults(&keeps, &name("tasks"), &agrees()),
        Vec::<&str>::new()
    );
}
