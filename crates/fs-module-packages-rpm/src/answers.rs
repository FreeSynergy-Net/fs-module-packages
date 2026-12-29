//! Reading the plain answers of `rpm -q`.
//!
//! Pattern: Parser (pure functions, no file and no program) - the version of exactly one name, and the sentence "not installed".
//! Written with AI help (Claude Sonnet 5.5).

use fs_core_os::Presence;
use fs_core_value::{CheckedName as _, PackageName, Version};
use fs_lib_system_program::Ended;

/// Name and version, one package per line; asked of the system and of a file in the same words.
pub(crate) const NAME_AND_VERSION: &str = "%{NAME}|%{VERSION}\\n";

/// What a successful query of the system lists under `name`; `None`: a line cannot be read or none is about `name`. One version is
/// present, several are unknown (multilib, installonly), a version that is no version is unknown.
pub(crate) fn installed(out: &str, name: &PackageName) -> Option<Presence> {
    let lines = out
        .lines()
        .map(|l| l.split_once('|'))
        .collect::<Option<Vec<_>>>()?;
    let versions: Vec<&str> = lines
        .into_iter()
        .filter(|(n, _)| *n == name.as_str())
        .map(|(_, v)| v.trim())
        .collect();
    match versions.as_slice() {
        [] => None,
        [one] => Some(
            Version::parse(one).map_or(Presence::Unknown, |v| Presence::present(&v.to_string())),
        ),
        _ => Some(Presence::Unknown),
    }
}

/// The sentence of `rpm` for exactly this name (it is started with `LC_ALL=C`), and no error beside it.
pub(crate) fn says_not_installed(ended: &Ended, name: &PackageName) -> bool {
    ended.out.trim_end() == format!("package {} is not installed", name.as_str())
        && !ended.error_text().contains("error:")
}

/// The two fields a package file holds, `NAME|VERSION`, exactly one line.
pub(crate) fn held(out: &str) -> Option<(&str, &str)> {
    let mut lines = out.lines();
    match (lines.next().and_then(|l| l.split_once('|')), lines.next()) {
        (Some(fields), None) => Some(fields),
        _ => None,
    }
}
