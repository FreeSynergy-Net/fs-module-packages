//! Rows of the polkit action (platform row 41): the file that is shipped says what it must, the text of `pkaction` is judged strictly, and
//! the action runs exactly the program the privilege part of the OS builds its line for.
//!
//! Pattern: Table of cases over the shipped data and over sample texts of `pkaction --verbose` (the format is the one of polkit).
#![cfg(target_os = "linux")]

use fs_module_packages_helper::{ACTION_ID, EXEC_PATH, POLICY, PolicyProblem, check_installed};

/// The text of an element, once, in the file.
fn text_of<'a>(xml: &'a str, tag: &str) -> &'a str {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    assert_eq!(xml.matches(&open).count(), 1, "{tag} appears once");
    let from = xml.find(&open).expect("the tag") + open.len();
    let to = xml.find(&close).expect("the end");
    &xml[from..to]
}

fn sample(any: &str, inactive: &str, active: &str) -> String {
    format!(
        "{ACTION_ID}:\n  description:       Install a package that FreeSynergy staged\n  message:           Authentication is required\n  vendor:            FreeSynergy\n  vendor_url:        https://github.com/FreeSynergy-Net\n  icon:              \n  implicit any:      {any}\n  implicit inactive: {inactive}\n  implicit active:   {active}\n  annotation:        org.freedesktop.policykit.exec.path -> {EXEC_PATH}\n"
    )
}

#[test]
fn the_shipped_file_has_one_action_that_asks_an_administrator_every_time() {
    assert_eq!(POLICY.matches("<action ").count(), 1);
    assert!(POLICY.contains(&format!("<action id=\"{ACTION_ID}\">")));
    assert_eq!(text_of(POLICY, "allow_any"), "no");
    assert_eq!(text_of(POLICY, "allow_inactive"), "no");
    assert_eq!(text_of(POLICY, "allow_active"), "auth_admin");
    assert!(!POLICY.contains("_keep"), "no answer is kept for a while");
}

#[test]
fn the_action_runs_the_helper_and_only_the_helper() {
    assert!(POLICY.contains(&format!(
        "<annotate key=\"org.freedesktop.policykit.exec.path\">{EXEC_PATH}</annotate>"
    )));
    assert_eq!(POLICY.matches("exec.path").count(), 1);
    assert_eq!(EXEC_PATH, "/usr/bin/fs-install-helper");
}

#[test]
fn an_installed_action_that_asks_as_shipped_is_good() {
    assert_eq!(check_installed(&sample("no", "no", "auth_admin")), Ok(()));
}

#[test]
fn every_looser_answer_is_a_problem() {
    for (any, inactive, active) in [
        ("yes", "no", "auth_admin"),
        ("no", "yes", "auth_admin"),
        ("no", "no", "yes"),
        ("no", "no", "auth_self"),
        ("no", "no", "auth_admin_keep"),
        ("auth_admin", "no", "auth_admin"),
        ("no", "auth_admin", "auth_admin"),
    ] {
        assert_eq!(
            check_installed(&sample(any, inactive, active)),
            Err(PolicyProblem::NotAdminEveryTime),
            "{any} {inactive} {active}"
        );
    }
}

#[test]
fn another_action_an_empty_answer_and_a_cut_answer_are_no_install() {
    assert_eq!(check_installed(""), Err(PolicyProblem::NotInstalled));
    assert_eq!(
        check_installed("org.freedesktop.policykit.exec:\n  implicit any: no\n"),
        Err(PolicyProblem::NotInstalled)
    );
    let cut = format!("{ACTION_ID}:\n  implicit any:      no\n  implicit active:   auth_admin\n");
    assert_eq!(check_installed(&cut), Err(PolicyProblem::Incomplete));
}

#[test]
fn the_real_machine_agrees_where_the_action_is_installed() {
    let file = std::path::Path::new("/usr/share/polkit-1/actions/net.freesynergy.install.policy");
    if !file.exists() {
        return; // a build machine: the platform row runs where the package is installed
    }
    let shipped = std::fs::read_to_string(file).expect("the installed policy");
    assert_eq!(shipped, POLICY, "the installed file is the shipped one");
    let out = std::process::Command::new("/usr/bin/pkaction")
        .args(["--verbose", "--action-id", ACTION_ID])
        .output()
        .expect("pkaction runs");
    assert_eq!(
        check_installed(&String::from_utf8_lossy(&out.stdout)),
        Ok(())
    );
}

#[test]
fn an_action_that_runs_another_program_or_two_or_none_is_no_install() {
    let good = sample("no", "no", "auth_admin");
    let other = good.replace(EXEC_PATH, "/usr/bin/other");
    let none = good.replace(
        &format!("  annotation:        org.freedesktop.policykit.exec.path -> {EXEC_PATH}\n"),
        "",
    );
    let twice = format!(
        "{good}  annotation:        org.freedesktop.policykit.exec.path -> /usr/bin/other\n"
    );
    for text in [other, none, twice] {
        assert_eq!(check_installed(&text), Err(PolicyProblem::WrongProgram));
    }
}

#[test]
fn the_message_is_static_and_names_no_package_or_version() {
    let message = text_of(POLICY, "message");
    assert!(
        !message.contains("$("),
        "no detail of the call is put into the message"
    );
    assert!(!message.to_lowercase().contains("version"));
}
