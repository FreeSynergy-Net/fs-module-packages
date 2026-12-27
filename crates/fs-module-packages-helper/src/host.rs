//! What the helper checks about the process it runs in, before any file is read.
//!
//! Pattern: Guard clauses - the helper works only as root, started by `pkexec` for a person (a non-root user id in `PKEXEC_UID`), and with
//! a plan place built from that number alone, never from `XDG_RUNTIME_DIR` or any other text the caller could have set.

/// The lowest user id of a person. System accounts (below it) have no plan place and are never read for.
pub const UID_MIN: u32 = 1000;

/// The user id `pkexec` names, when it is usable: one number, not below [`UID_MIN`] (root and system accounts are no person to read for).
#[must_use]
pub fn person_of(pkexec_uid: Option<&str>) -> Option<u32> {
    let text = pkexec_uid?;
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse::<u32>().ok().filter(|uid| *uid >= UID_MIN)
}

/// The primary group of the person, read from the runtime folder `/run/user/<uid>` that the login service made for exactly this user:
/// it must be a real folder (no link), owned by `uid`, closed to group and others. `None` when it is not so: nothing is read then.
#[must_use]
pub fn person_gid(uid: u32) -> Option<u32> {
    use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
    let facts = std::fs::symlink_metadata(format!("/run/user/{uid}")).ok()?;
    (facts.is_dir() && facts.uid() == uid && facts.permissions().mode().trailing_zeros() >= 6)
        .then(|| facts.gid())
}
