//! The run of the helper, step by step.
//!
//! Pattern: Pipeline with one failure type - every step returns `Result<_, HelperRefusal>`, `?` carries it to the end, and `run` turns it
//! into the one outward answer after the audit line.

use std::ffi::OsString;
use std::io::Cursor;

use fs_core_door_signing::{MAX_PLAN, PlanVerifier};
use fs_core_os::{Fingerprint, Order, PlanId, Staged};
use fs_core_time::Utc;
use fs_core_value::CheckedName as _;
use fs_core_value::{PackageName, Version};
use fs_module_packages_plan::{InstallPlan, StagedName, content_id};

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
    /// The plan file is not the file the prompt named: its digest is not the plan id.
    Content,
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

/// What the audit line says about a run, as far as the run got.
#[derive(Default)]
struct Trace {
    plan: Option<PlanId>,
    package: Option<String>,
    version: Option<String>,
    digest: Option<String>,
    signer: Option<String>,
}

impl Trace {
    fn line(&self, person: u32, result: &str) -> String {
        let dash = |value: &Option<String>| value.clone().unwrap_or_else(|| "-".to_owned());
        format!(
            "uid={person} plan={} package={} version={} digest={} signer={} result={result}",
            self.plan.map_or_else(|| "-".to_owned(), |id| id.to_hex()),
            dash(&self.package),
            dash(&self.version),
            dash(&self.digest),
            dash(&self.signer),
        )
    }
}

/// The helper: `args` are the arguments AFTER the program name, `person` the user id that asked (for the audit line only), `now` the clock
/// the signature is judged against.
pub fn run<V: PlanVerifier>(
    args: &[OsString],
    person: u32,
    now: Utc,
    store: &dyn PlanStore,
    verifier: &V,
    installer: &dyn Installer,
    audit: &dyn Audit,
) -> Outcome {
    let mut trace = Trace::default();
    match steps(args, now, store, verifier, installer, &mut trace) {
        Ok(()) => {
            audit.note(&trace.line(person, "installed"));
            Outcome::Installed
        }
        Err(why) => {
            audit.note(&trace.line(person, &format!("refused:{why:?}")));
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
    trace: &mut Trace,
) -> Result<(), HelperRefusal> {
    let id = plan_id(args)?;
    trace.plan = Some(id);
    let files = store.plan_files(id).map_err(|_| HelperRefusal::Store)?;
    // the id names the content: the bytes just read (and verified below, the same buffer) must be the bytes the prompt named
    if content_id(&files.plan) != id {
        return Err(HelperRefusal::Content);
    }
    let proven = verifier
        .verify(&id, Cursor::new(files.plan), &files.signature, now)
        .map_err(|_| HelperRefusal::Verify)?;
    if content_id(proven.bytes()) != id {
        return Err(HelperRefusal::Content);
    }
    let plan = InstallPlan::from_verified(&proven).map_err(|_| HelperRefusal::Plan)?;
    trace.package = Some(plan.package().as_str().to_owned());
    trace.version = Some(format!("{:?}", plan.version()));
    trace.digest = Some(plan.digest().to_hex());
    trace.signer = Some(proven.fingerprint().to_owned());
    let signer = Fingerprint::parse(proven.fingerprint()).ok_or(HelperRefusal::Signer)?;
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
