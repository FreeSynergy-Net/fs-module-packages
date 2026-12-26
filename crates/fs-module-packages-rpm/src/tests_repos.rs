//! The repository guard: only ids `dnf` lists are switched off, the flags stand before `--`, a failed query installs nothing.
//!
//! Pattern: Specification rows - ported from the sealed run of the old kind. Written with AI help (Claude Sonnet 5.5).
use fs_module_packages_system::{Argument, RepoId};

use crate::test_kit::Bench;

const REPOS: &str = "repo id   repo name    status\nfedora    Fedora 45    enabled\nchannel   Our channel  enabled\n";

fn ids(list: &[&str]) -> Vec<RepoId> {
    list.iter().map(|t| RepoId::parse(t).unwrap()).collect()
}

fn bench(list: &[&str], repolist: (i32, &str)) -> Bench {
    let bench = Bench::new_off(ids(list));
    bench.set(|s| s.repolist = Some((repolist.0, repolist.1.to_owned())));
    bench
}

#[test]
fn only_ids_dnf_lists_are_switched_off_and_after_the_other_flags() {
    let bench = bench(&["channel", "absent"], (0, REPOS));
    bench.place("tasks|1.0.0").unwrap();
    let ran = &bench.as_root()[0];
    let n = crate::flags::INSTALL.len();
    assert_eq!(ran.args[n], "--disablerepo=channel");
    assert_eq!(ran.args[n + 1], "--");
    // `absent` is not listed: not named (dnf would refuse the whole run)
    assert_eq!(ran.args.len(), 1 + n + 2);
    assert!(
        ran.args
            .iter()
            .any(|a| a == "--setopt=install_weak_deps=False")
    );
}

#[test]
fn the_flags_stand_before_the_marker_in_list_order() {
    let bench = bench(&["channel", "fedora"], (0, REPOS));
    bench.place("tasks|1.0.0").unwrap();
    let typed = &bench.as_root()[0].typed;
    let marker = typed
        .iter()
        .position(|a| *a == Argument::EndOfOptions)
        .unwrap();
    let repos: Vec<usize> = (0..typed.len())
        .filter(|i| matches!(typed[*i], Argument::DisableRepo(_)))
        .collect();
    assert_eq!(repos.len(), 2);
    assert!(repos.iter().all(|i| *i < marker));
    assert!(matches!(&typed[repos[0]], Argument::DisableRepo(id) if id.as_str() == "channel"));
    assert!(matches!(&typed[repos[1]], Argument::DisableRepo(id) if id.as_str() == "fedora"));
}

#[test]
fn a_system_without_the_repository_still_takes_no_weak_dependencies() {
    let bench = bench(
        &["channel"],
        (0, "repo id repo name status\nfedora F enabled\n"),
    );
    bench.place("tasks|1.0.0").unwrap();
    let args = &bench.as_root()[0].args;
    assert!(args.iter().any(|a| a == "--setopt=install_weak_deps=False"));
    assert!(!args.iter().any(|a| a.starts_with("--disablerepo")));
}

#[test]
fn repositories_that_cannot_be_asked_install_nothing() {
    let bench = bench(&["channel"], (1, ""));
    let refused = bench.place("tasks|1.0.0").unwrap_err();
    assert!(refused.starts_with("repositories-unknown"), "{refused}");
    assert!(bench.as_root().is_empty() && bench.clean());
}

#[test]
fn an_empty_list_asks_nothing_and_names_nothing() {
    let bench = bench(&[], (1, ""));
    bench.place("tasks|1.0.0").unwrap();
    assert!(
        bench
            .calls()
            .iter()
            .all(|c| !format!("{c:?}").contains("repolist"))
    );
    assert!(
        !bench.as_root()[0]
            .args
            .iter()
            .any(|a| a.starts_with("--disablerepo"))
    );
}

#[test]
fn a_repository_id_is_never_an_option() {
    for bad in ["", "-y", "a b", "x=1", "a*", "--disablerepo=x"] {
        assert_eq!(RepoId::parse(bad), None, "{bad}");
    }
}
