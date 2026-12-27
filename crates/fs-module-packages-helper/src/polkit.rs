//! The polkit action of the install helper, and the check that it is installed the way it is shipped.
//!
//! Pattern: Specification of an external fact - the policy file is DATA of this crate (`data/net.freesynergy.install.policy`, shipped to
//! `/usr/share/polkit-1/actions/` by the package that ships the helper); the question "is the action there, and does it ask for an
//! administrator every time" is answered from the text `pkaction --verbose --action-id <id>` prints, never from a guess. Nothing here
//! starts a program: the caller runs `pkaction` (a tool of the closed list of the node) and hands the text over.

/// The one action of FreeSynergy.
pub const ACTION_ID: &str = "net.freesynergy.install";

/// The program the action runs through `pkexec`: the helper, and nothing else.
pub const EXEC_PATH: &str = "/usr/bin/fs-install-helper";

/// The policy file as shipped.
pub const POLICY: &str = include_str!("../data/net.freesynergy.install.policy");

/// Why an installed action is not the one that is shipped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PolicyProblem {
    /// `pkaction` named no such action (the text is empty or names another).
    NotInstalled,
    /// A line of the answer is missing.
    Incomplete,
    /// The action does not run exactly the helper (the `exec.path` annotation is missing, twice, or another path).
    WrongProgram,
    /// The person is not asked as an administrator, every time, for an active session only: any other word (`yes`, `auth_self`,
    /// `auth_admin_keep`, or an answer for an inactive or remote session) is a problem.
    NotAdminEveryTime,
}

/// Checks the text of `pkaction --verbose --action-id net.freesynergy.install`: the action is there, an active local session is asked as
/// an administrator EVERY time (`auth_admin`, never `_keep`, never `yes`), a remote or inactive session is not allowed at all, and it runs exactly
/// the helper (the one `exec.path` annotation is [`EXEC_PATH`]). `pkaction` shows the defaults of the action file only: it sees no rule of
/// `rules.d`, so an administrator's override there is NOT checked by this function.
///
/// # Errors
/// The first [`PolicyProblem`] found.
pub fn check_installed(pkaction_text: &str) -> Result<(), PolicyProblem> {
    let first = pkaction_text.lines().next().map(str::trim);
    if first != Some(&format!("{ACTION_ID}:")[..]) {
        return Err(PolicyProblem::NotInstalled);
    }
    let answer = |key: &str| {
        pkaction_text
            .lines()
            .map(str::trim)
            .find_map(|line| line.strip_prefix(key))
            .map(str::trim)
    };
    let (any, inactive, active) = (
        answer("implicit any:"),
        answer("implicit inactive:"),
        answer("implicit active:"),
    );
    let (Some(any), Some(inactive), Some(active)) = (any, inactive, active) else {
        return Err(PolicyProblem::Incomplete);
    };
    if !(any == "no" && inactive == "no" && active == "auth_admin") {
        return Err(PolicyProblem::NotAdminEveryTime);
    }
    // the program: exactly one `exec.path` annotation, and it is the helper
    let paths: Vec<&str> = pkaction_text
        .lines()
        .map(str::trim)
        .filter_map(|line| line.strip_prefix("annotation:"))
        .filter_map(|rest| {
            rest.trim()
                .strip_prefix("org.freedesktop.policykit.exec.path ->")
        })
        .map(str::trim)
        .collect();
    if paths == [EXEC_PATH] {
        Ok(())
    } else {
        Err(PolicyProblem::WrongProgram)
    }
}
