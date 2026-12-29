//! Pattern: Template Method – the fixed order of writing a plan: the plan from checked values (format `fs-install-plan/2`, the one type
//! and reader of `fs-core-os`), the render (which reads its own output back), the signature of the person, then the files, the plan
//! last. Nothing is written until the signature exists. The id is the one `PlanBytes::id` names; this file never computes or re-renders it.

use fs_core_os::{
    InstallPlan, PlanId, PlanNonce, PlanStep, PlanSystem, StagedName, UserId,
};
use fs_core_time::{BootId, Ticks};
use fs_core_value::{CheckedName as _, Digest, PackageName, Version};
use fs_packages_install_plan::render;

use crate::installer::Refused;
use crate::plan_files::{PlanFiles, PlanSet};
use crate::plan_signer::{PlanAnswer, PlanSigner};

/// What a plan needs that is not in the offer: who approves, which boot, until when, and a fresh nonce. The composition names the real
/// one (the person's user id, the boot id and the boot clock of the node, a random nonce); a test names a fixed one. Nothing here is read
/// from offer text.
pub trait PlanContext: Send + Sync {
    /// The person the prompt names: the plan is for this user only.
    fn user(&self) -> UserId;
    /// The boot the plan is for.
    fn boot(&self) -> BootId;
    /// The boot-clock ticks the plan holds until (a short time from now).
    fn expires(&self) -> Ticks;
    /// A fresh nonce: two plans of the same content are two plans.
    fn nonce(&self) -> PlanNonce;
}

/// What a plan is made from, as the install has it after the verify.
#[derive(Clone, Copy, Debug)]
pub struct PlanRequest<'a> {
    /// The package name.
    pub package: &'a str,
    /// The version.
    pub version: &'a str,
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
    context: Box<dyn PlanContext>,
}

impl PlanWriter {
    /// A writer over the signer (the person's approval), the place of the files and the context of the plan.
    #[must_use]
    pub fn new(
        signer: Box<dyn PlanSigner>,
        files: Box<dyn PlanFiles>,
        context: Box<dyn PlanContext>,
    ) -> Self {
        Self {
            signer,
            files,
            context,
        }
    }

    /// Writes the plan, its signature and the staged file, and names the plan id.
    ///
    /// # Errors
    /// [`Refused`]: `plan-refused` (a value or the draft is not accepted; no detail, one equal answer), `plan-declined` (the person
    /// said no), `plan-pending` (not decided yet), `plan-not-written` (the door failed or the files could not be made; the detail is
    /// the closed code). Nothing stays on disk in any of these.
    pub fn write(&self, request: &PlanRequest<'_>) -> Result<PlanId, Refused> {
        let refused = || Refused::new("plan-refused");
        let step = PlanStep::Install {
            system: PlanSystem::Rpm,
            name: PackageName::parse(request.package).map_err(|_| refused())?,
            version: Version::parse(request.version).map_err(|_| refused())?,
            digest: Digest::parse(request.digest_hex).map_err(|_| refused())?,
            size: u64::try_from(request.staged.len()).map_err(|_| refused())?,
            staged: StagedName::parse(request.staged_name).ok_or_else(refused)?,
        };
        let plan = InstallPlan::new(
            self.context.nonce(),
            self.context.user(),
            self.context.boot(),
            self.context.expires(),
            vec![step],
        )
        .map_err(|_| refused())?;
        let plan = render(&plan).map_err(|_| refused())?;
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
