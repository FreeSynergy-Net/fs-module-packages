//! The real helper: the pieces joined for the process, and the guards in front of them.
//!
//! Pattern: Composition root - everything the run needs is made here from constants of the installation and the one user id `pkexec`
//! names; the run itself ([`crate::run`]) knows only ports. A guard that fails is the same refusal as any other (one answer outward, one
//! audit line).

use std::ffi::OsString;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use fs_core_door_signing::{KeyPlanVerifier, TrustedKeys};
use fs_core_os::SYSTEM_DATA;
use fs_core_time::Utc;

use crate::audit::LogFile;
use crate::host::{person_gid, person_of};
use crate::installer::{RpmInstaller, STAGE_DIR};
use crate::store::PersonStore;
use crate::{Audit as _, Outcome, run};

/// The pinned keys of the installation (root-owned, below the one place of package-owned data).
pub const KEYS_FILE: &str = "/usr/share/freesynergy/trusted-keys";

/// The helper as the process runs it: `args` after the program name, `pkexec_uid` the value of `PKEXEC_UID` (or none).
#[must_use]
pub fn run_process(args: &[OsString], pkexec_uid: Option<&str>) -> Outcome {
    let audit = LogFile::standard();
    let refuse = |why: &str| {
        audit.note(&format!("refused: {why}"));
        Outcome::Refused
    };
    if !rustix::process::geteuid().is_root() {
        return refuse("not root");
    }
    let Some(uid) = person_of(pkexec_uid) else {
        return refuse("no person");
    };
    let Some(gid) = person_gid(uid) else {
        return refuse("runtime folder");
    };
    debug_assert!(Path::new(KEYS_FILE).starts_with(SYSTEM_DATA));
    let Ok(keys) = TrustedKeys::load_system(Path::new(KEYS_FILE)) else {
        return refuse("keys");
    };
    let Ok(installer) = RpmInstaller::at(Path::new(STAGE_DIR)) else {
        return refuse("stage folder");
    };
    let store = PersonStore::new(uid, gid, PersonStore::place_of(uid));
    let verifier = KeyPlanVerifier::new(keys, Duration::ZERO);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|since| i64::try_from(since.as_millis()).ok());
    let Some(now) = now else {
        return refuse("clock");
    };
    run(
        args,
        uid,
        Utc::from_millis(now),
        &store,
        &verifier,
        &installer,
        &audit,
    )
}
