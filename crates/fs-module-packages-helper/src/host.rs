//! What the helper checks about the process it runs in, before any file is read.
//!
//! Pattern: Guard clauses - the helper works only as root, started by `pkexec` for a person (a non-root user id in `PKEXEC_UID`), and with
//! a plan place built from that number alone, never from `XDG_RUNTIME_DIR` or any other text the caller could have set.

/// The user id `pkexec` names, when it is usable: one number, not 0 (root asked is no person to read for).
#[must_use]
pub fn person_of(pkexec_uid: Option<&str>) -> Option<u32> {
    let text = pkexec_uid?;
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse::<u32>().ok().filter(|uid| *uid != 0)
}
