//! Pattern: Template Method – the fixed order of writing a plan: the draft from checked values, the render (which reads its own output
//! back), the signature of the person, then the files, the plan last. Nothing is written until the signature exists. The id is the one
//! `PlanBytes::id` names; this file never computes or re-renders it.

use fs_core_install_plan::{PlanDraft, StagedDigest, StagedName};
use fs_core_os::{PackageSystemName, PlanId, RepoId};
use fs_core_value::{CheckedName as _, PackageName, Version};

use crate::installer::Refused;
use crate::plan_files::{PlanFiles, PlanSet};
use crate::plan_signer::{PlanAnswer, PlanSigner};

/// The only package system the helper installs with so far.
pub const SYSTEM: &str = "rpm";

/// What a plan is made from, as the install has it after the verify.
#[derive(Clone, Copy, Debug)]
pub struct PlanRequest<'a> {
    /// The package name.
    pub package: &'a str,
    /// The version.
    pub version: &'a str,
    /// The repository the verified offer came from, as the offer source names it (typed, never copied from offer text).
    pub source: &'a RepoId,
    /// The SHA-256 of the staged file as the door verified it, as 64 lowercase hex digits.
    pub digest_hex: &'a str,
    /// The name of the staged file in the private place (derived from the digest, never from offer text).
    pub staged_name: &'a str,
    /// The staged bytes.
    pub staged: &'a [u8],
}

/// Writes the plan of an install.
pub struct PlanWriter {
    signer: Box<dyn PlanSigner>,
    files: Box<dyn PlanFiles>,
}

impl PlanWriter {
    /// A writer over the signer (the person's approval) and the place of the files.
    #[must_use]
    pub fn new(signer: Box<dyn PlanSigner>, files: Box<dyn PlanFiles>) -> Self {
        Self { signer, files }
    }

    /// Writes the plan, its signature and the staged file, and names the plan id.
    ///
    /// # Errors
    /// [`Refused`]: `plan-refused` (a value or the draft is not accepted; no detail, one equal answer), `plan-declined` (the person
    /// said no), `plan-pending` (not decided yet), `plan-not-written` (the door failed or the files could not be made; the detail is
    /// the closed code). Nothing stays on disk in any of these.
    pub fn write(&self, request: &PlanRequest<'_>) -> Result<PlanId, Refused> {
        let refused = || Refused::new("plan-refused");
        let draft = PlanDraft::new(
            PackageName::parse(request.package).map_err(|_| refused())?,
            Version::parse(request.version).map_err(|_| refused())?,
            PackageSystemName::parse(SYSTEM).map_err(|_| refused())?,
            request.source.clone(),
            StagedDigest::from_hex(request.digest_hex).ok_or_else(refused)?,
            StagedName::parse(request.staged_name).ok_or_else(refused)?,
        );
        let plan = draft.render().map_err(|_| refused())?;
        let signature = match self.signer.sign(plan.bytes()) {
            Ok(PlanAnswer::Signed(signature)) => signature,
            Ok(PlanAnswer::Declined) => return Err(Refused::new("plan-declined")),
            Ok(PlanAnswer::Pending) => return Err(Refused::new("plan-pending")),
            Err(no) => {
                return Err(Refused::with(
                    "plan-not-written",
                    format!("signer: {}", no.code),
                ));
            }
        };
        let id = plan.id();
        self.files
            .put(&PlanSet {
                id_hex: &id.to_hex(),
                staged_name: request.staged_name,
                staged: request.staged,
                plan: plan.bytes(),
                signature: &signature,
            })
            .map_err(|no| Refused::with("plan-not-written", format!("files: {}", no.code)))?;
        Ok(id)
    }
}
