//! The run of the helper, step by step.
//!
//! Pattern: Pipeline with one failure type - every step returns `Result<_, HelperRefusal>`, `?` carries it to the end, and `run` turns it
//! into the one outward answer after the audit line.

use std::ffi::OsString;
use std::io::Cursor;

use fs_core_door_signing::{MAX_PLAN, PlanVerifier};
use fs_core_os::{Fingerprint, Order, PlanId, Staged};
use fs_core_time::Utc;
use fs_core_value::{PackageName, Version};
use fs_module_packages_plan::{InstallPlan, StagedName};

use crate::ports::{Audit, Installer, PlanStore};

/// The longest staged file the helper reads (the same bound as the door's content limit: 2 GiB).
pub(crate) const STAGED_LIMIT: u64 = 2 * 1024 * 1024 * 1024;

/// How a run ended, for the process: exit code 0 or 1 and, for a refusal, the same words every time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The package was placed.
    Installed,
    /// Anything else, with ONE answer.
    Refused,
}

impl Outcome {
    /// The exit code of the process.
    #[must_use]
    pub const fn exit_code(self) -> u8 {
        match self {
            Self::Installed => 0,
            Self::Refused => 1,
        }
    }

    /// What the helper says on its error stream: one line for every refusal, never a reason.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::Installed => "",
            Self::Refused => "the install is refused",
        }
    }
}

/// The reasons, for the audit only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum HelperRefusal {
    /// Not exactly one argument, or it is no plan id.
    Arguments,
    /// The plan place or a file of it was refused.
    Store,
    /// The signature did not hold, or the plan is too big, or the clock is not believed.
    Verify,
    /// The verified bytes are not the closed plan format (the reason inside the plan crate's audit value).
    Plan,
    /// The signer fingerprint of the verifier is no fingerprint.
    Signer,
    /// The staged file is not the file the plan names (its digest differs).
    Digest,
    /// The package system refused.
    Install,
}

/// The helper: `args` are the arguments AFTER the program name; `now` is the clock the signature is judged against.
pub fn run<V: PlanVerifier>(
    args: &[OsString],
    now: Utc,
    store: &dyn PlanStore,
    verifier: &V,
    installer: &dyn Installer,
    audit: &dyn Audit,
) -> Outcome {
    match steps(args, now, store, verifier, installer) {
        Ok(()) => {
            audit.note("installed");
            Outcome::Installed
        }
        Err(why) => {
            audit.note(&format!("refused: {why:?}"));
            Outcome::Refused
        }
    }
}

fn steps<V: PlanVerifier>(
    args: &[OsString],
    now: Utc,
    store: &dyn PlanStore,
    verifier: &V,
    installer: &dyn Installer,
) -> Result<(), HelperRefusal> {
    let id = plan_id(args)?;
    let files = store.plan_files(id).map_err(|_| HelperRefusal::Store)?;
    let verified = verifier
        .verify(&id, Cursor::new(files.plan), &files.signature, now)
        .map_err(|_| HelperRefusal::Verify)?;
    let plan = InstallPlan::from_verified(&verified).map_err(|_| HelperRefusal::Plan)?;
    let signer = Fingerprint::parse(verified.fingerprint()).ok_or(HelperRefusal::Signer)?;
    place_staged(
        plan.package(),
        plan.version(),
        plan.staged(),
        plan.digest().as_bytes(),
        signer,
        store,
        installer,
    )
}

/// The tail of the run on the values of a plan: read the staged file once, make a `Staged` (digest computed here, equal to the plan's),
/// place it.
pub(crate) fn place_staged(
    package: &PackageName,
    version: &Version,
    staged_name: &StagedName,
    digest: &[u8; 32],
    signer: Fingerprint,
    store: &dyn PlanStore,
    installer: &dyn Installer,
) -> Result<(), HelperRefusal> {
    let bytes = store
        .staged_file(staged_name, STAGED_LIMIT)
        .map_err(|_| HelperRefusal::Store)?;
    let staged = Staged::new(bytes, digest, signer).map_err(|_| HelperRefusal::Digest)?;
    let order = Order::new(package, version.clone(), &staged, "");
    installer.place(&order).map_err(|_| HelperRefusal::Install)
}

/// Exactly one argument, and it is a plan id.
fn plan_id(args: &[OsString]) -> Result<PlanId, HelperRefusal> {
    let [one] = args else {
        return Err(HelperRefusal::Arguments);
    };
    one.to_str()
        .and_then(PlanId::from_hex)
        .ok_or(HelperRefusal::Arguments)
}

/// The plan of the helper never exceeds what the verifier reads.
const _: () = assert!(MAX_PLAN <= 64 * 1024);
