//! The typed repository argument: `--disablerepo=<id>` for a checked id, before the end-of-options marker only.

#![cfg(feature = "kit")]
#![allow(clippy::result_large_err)]

use fs_module_packages_system::{
    Argument, ElevatedRun, OsRefusalKind, PackageName, ProgramOrigin, RepoId, TrustedProgram,
};

fn tool() -> TrustedProgram {
    TrustedProgram::made_up_for_kit("/usr/bin/dnf".into(), ProgramOrigin::SystemTool)
}

fn repo(text: &str) -> Argument {
    Argument::DisableRepo(RepoId::parse(text).expect("a repository id"))
}

#[test]
fn an_id_is_a_plain_name_that_cannot_be_read_as_an_option() {
    for ok in [
        "fedora",
        "updates-testing",
        "rpmfusion-free.el9",
        "copr:user:p",
        "a_b",
        &"a".repeat(128),
    ] {
        assert_eq!(RepoId::parse(ok).unwrap().as_str(), ok);
    }
    for bad in [
        "",
        "-x",
        "--all",
        "a b",
        "a=b",
        "a*",
        "a/b",
        "a\n",
        "é",
        &"a".repeat(129),
    ] {
        assert!(RepoId::parse(bad).is_none(), "{bad:?}");
    }
}

#[test]
fn the_flag_has_the_form_the_tool_reads_and_keeps_its_place_before_the_marker() {
    let run = ElevatedRun::made_up_for_kit(
        tool(),
        vec![
            Argument::Flag("install"),
            repo("fedora"),
            repo("updates"),
            Argument::EndOfOptions,
            Argument::Package(PackageName::new("tasks").unwrap()),
        ],
    )
    .unwrap();
    let words: Vec<String> = run
        .arguments()
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        words,
        [
            "install",
            "--disablerepo=fedora",
            "--disablerepo=updates",
            "--",
            "tasks"
        ]
    );
}

#[test]
fn an_option_after_the_marker_is_refused_when_the_run_is_built() {
    let refused =
        ElevatedRun::made_up_for_kit(tool(), vec![Argument::EndOfOptions, repo("fedora")])
            .unwrap_err();
    assert_eq!(refused.kind(), OsRefusalKind::Forbidden);
}

#[test]
fn every_option_after_the_marker_is_refused_a_flag_too() {
    let refused = ElevatedRun::made_up_for_kit(
        tool(),
        vec![
            Argument::EndOfOptions,
            Argument::Flag("-y"),
            Argument::Package(PackageName::new("tasks").unwrap()),
        ],
    )
    .unwrap_err();
    assert_eq!(refused.kind(), OsRefusalKind::Forbidden);
    // the same flag before the marker is the ordinary run
    assert!(
        ElevatedRun::made_up_for_kit(
            tool(),
            vec![
                Argument::Flag("-y"),
                Argument::EndOfOptions,
                Argument::Package(PackageName::new("tasks").unwrap()),
            ],
        )
        .is_ok()
    );
}
