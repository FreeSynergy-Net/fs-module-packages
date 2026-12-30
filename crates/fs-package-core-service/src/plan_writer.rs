//! Pattern: Template Method – the fixed order of writing a plan: the plan from checked values (format `fs-install-plan/2`, the one type
//! and reader of `fs-core-os`), the render (which reads its own output back), the signature of the person, then the files, the plan
//! last. ONE plan holds every member of a closure (one install step each) and carries ONE signature. Nothing is written until the signature exists. The id is the one `PlanBytes::id` names; this file never computes or re-renders it.

use fs_core_os::{InstallPlan, PlanId, PlanNonce, PlanStep, PlanSystem, StagedName, UserId};
use fs_core_time::{BootId, Ticks};
use fs_core_value::{CheckedName as _, Digest, PackageName, Version};
use fs_packages_install_plan::render;
use sha2::{Digest as _, Sha256};

use crate::outcome::Refused;
use crate::plan_files::{PlanFiles, PlanSet, StagedFile};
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

/// One member of a plan, as the install has it after the verify.
#[derive(Clone, Copy, Debug)]
pub struct PlanMember<'a> {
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

/// What ONE plan is made from: every member of the closure, in the order of its steps (dependency first). The helper installs all
/// of them in ONE transaction.
#[derive(Clone, Copy, Debug)]
pub struct PlanRequest<'a> {
    /// The members, one install step each.
    pub members: &'a [PlanMember<'a>],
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

    /// Writes the ONE plan of every member (one install step each, in request order), its ONE signature and the staged file of every
    /// member, and names the plan id.
    ///
    /// # Errors
    /// [`Refused`]: `plan-refused` (a value or the draft is not accepted; no detail, one equal answer), `plan-declined` (the person
    /// said no), `plan-pending` (not decided yet), `plan-not-written` (the door failed or the files could not be made; the detail is
    /// the closed code). Nothing stays on disk in any of these. No member or more than [`fs_core_os::MAX_STEPS`] members are a
    /// `plan-refused`.
    pub fn write(&self, request: &PlanRequest<'_>) -> Result<PlanId, Refused> {
        let refused = || Refused::new("plan-refused");
        let steps = request
            .members
            .iter()
            .map(|member| step(member).ok_or_else(refused))
            .collect::<Result<Vec<_>, _>>()?;
        let plan = InstallPlan::new(
            self.context.nonce(),
            self.context.user(),
            self.context.boot(),
            self.context.expires(),
            steps,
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
        let staged: Vec<StagedFile<'_>> = request
            .members
            .iter()
            .map(|member| StagedFile {
                name: member.staged_name,
                bytes: member.staged,
            })
            .collect();
        self.files
            .put(&PlanSet {
                id_hex: &id.to_hex(),
                staged: &staged,
                plan: plan.bytes(),
                signature: &signature,
            })
            .map_err(|no| Refused::with("plan-not-written", format!("files: {}", no.code)))?;
        Ok(id)
    }
}

/// The install step of one member: every value typed from the verified member, none from offer text; `None` when one does not parse.
fn step(member: &PlanMember<'_>) -> Option<PlanStep> {
    // the plan is signed by the person over what the staged file REALLY is: the digest the member names is the SHA-256 of the staged
    // bytes, and the staged name is derived from that digest, never an offer's word (a member that lies is a refused plan)
    let measured = Digest::from_bytes(Sha256::digest(member.staged).into());
    if Digest::parse(member.digest_hex).ok()? != measured
        || member.staged_name != format!("{}.rpm", member.digest_hex)
    {
        return None;
    }
    Some(PlanStep::Install {
        system: PlanSystem::Rpm,
        name: PackageName::parse(member.package).ok()?,
        version: Version::parse(member.version).ok()?,
        digest: Digest::parse(member.digest_hex).ok()?,
        size: u64::try_from(member.staged.len()).ok()?,
        staged: StagedName::parse(member.staged_name)?,
    })
}
