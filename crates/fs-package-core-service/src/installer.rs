//! Pattern: Template Method – the fixed order of one install: offer, closure, gates of every member, trusted keys, then per member bytes,
//! measure, signature operator, stage; then ONE plan (or, for a closure of one member without plans, the place). Every step that refuses
//! ends the install with ONE [`Refused`]; nothing is written or placed before every member held every step.
//!
//! Guarantees:
//! 1. ALL OR NOTHING: the closure of the asked offer (`fs_package::Closure`: the offer and every offer it requires, transitively,
//!    cycles included) is staged member by member in memory; the first member that fails ends the install, and the staged bytes of
//!    the members before it are dropped with it: no plan, no file.
//! 2. EVERY member is signed by a trusted key and its bytes have the digest its own offer names (the same check path as a single
//!    install); the trusted keys are read ONCE per install, for the scope of the install.
//! 3. ONE transaction: a closure of more than one member goes only by a plan (one `InstallPlan`, one `PlanStep::Install` per member in
//!    closure order, one signature over the one plan); without plans it is refused `closure-needs-plan`, never placed one by one.

use fs_core_value::CheckedName as _;
use fs_door_client::{OwnerRule, Verified};
use fs_package::{Admitted, Closure, Gates, Machine, SignatureTrust};

use crate::outcome::{Installed, InstalledMember, Refused};
use crate::plan_writer::{PlanMember, PlanRequest, PlanWriter};
use crate::ports::{InstallTarget, OfferSource, Signatures};
use crate::trusted_keys::TrustScope;

/// The install of one offer by name, with its closure, over its ports.
pub struct Installer {
    gates: Gates,
    machine: Machine,
    source: Box<dyn OfferSource>,
    signatures: Signatures,
    target: Box<dyn InstallTarget>,
    plans: Option<PlanWriter>,
    owner: OwnerRule,
}

/// One member after the check: what the plan names and the bytes the operator vouched for.
struct StagedMember {
    member: InstalledMember,
    staged: fs_core_os::Staged,
}

impl Installer {
    /// An installer: the gates and the machine they judge for, the source of offers, what the signature is checked with, the target
    /// and the OWNER: the one person of this installation. No installer exists without an owner (a caller that is not that person
    /// acting for themselves is refused with `not-owner` before anything is read). The trust records are read with the caller's
    /// stamp and the target is one folder: the owner binds the folder to its person.
    #[must_use]
    pub fn new(
        gates: Gates,
        machine: Machine,
        source: Box<dyn OfferSource>,
        signatures: Signatures,
        target: Box<dyn InstallTarget>,
        owner: OwnerRule,
    ) -> Self {
        Self {
            gates,
            machine,
            source,
            signatures,
            target,
            plans: None,
            owner,
        }
    }

    /// The install goes by a plan: after the verify the plan is written (and signed by the person) INSTEAD of the target placing the
    /// package; the helper installs from it.
    #[must_use]
    pub fn with_plans(mut self, plans: PlanWriter) -> Self {
        self.plans = Some(plans);
        self
    }

    /// The folder the files of the package `name` were placed in, when the target knows it (where its installed program file lies).
    #[must_use]
    pub fn program_folder(&self, name: &str) -> Option<std::path::PathBuf> {
        self.target.program_folder(name)
    }

    /// Installs the offer `name` and everything it requires for the caller of `call` (the trusted keys are read with its stamp).
    ///
    /// # Errors
    /// [`Refused`]: `not-owner`, `not-offered`, `requirement-not-offered`, `closure-too-large`, `closure-needs-plan`, `gates-refused` (detail: the
    /// first gate and reason), `requirement-gate-refused` (detail: the member, its first gate and reason), `not-trusted` (detail: the
    /// code of [`crate::trusted_keys::TrustRefusal`]: nobody is trusted), `no-bytes`, `wrong-bytes` (not the hash the offer names),
    /// `not-signed`, `place-refused`, and with plans `plan-refused`, `plan-declined`, `plan-pending`, `plan-not-written`. For a
    /// required member (not the asked offer) the detail of `no-bytes`, `wrong-bytes` and `not-signed` starts with its name.
    pub fn install(&self, call: &Verified, name: &str) -> Result<Installed, Refused> {
        self.owner
            .check(call)
            .map_err(|_| Refused::new("not-owner"))?;
        let offer = self
            .source
            .offer(name)
            .ok_or_else(|| Refused::new("not-offered"))?;
        let closure = Closure::resolve(offer, |wanted| self.source.offer(wanted.as_str()))?;
        if closure.members().len() > 1 && self.plans.is_none() {
            return Err(Refused::new("closure-needs-plan"));
        }
        let admitted = closure.judge(&self.gates, &self.machine)?;
        let at = self.signatures.clock.unix_seconds();
        // The trusted keys are read fresh for THIS install and judged at its time, for the scope of the install: by plan (the helper
        // installs for the machine) it is the machine, else the scope of the target. A set that trusts nobody ends it here.
        let scope = if self.plans.is_some() {
            TrustScope::Machine
        } else {
            self.target.scope()
        };
        let keys = self
            .signatures
            .keys
            .trusted(call, scope, at)
            .map_err(|refusal| Refused::with("not-trusted", refusal.as_str().to_owned()))?;
        let trust = SignatureTrust {
            checks: &self.signatures.checks,
            keys: &keys,
            at,
        };
        let root = closure.root().name.clone();
        let staged = admitted
            .iter()
            .map(|one| self.stage(&trust, one, *one.package() != root))
            .collect::<Result<Vec<_>, _>>()?;
        let root = staged
            .iter()
            .position(|one| one.member.package == root.as_str())
            .unwrap_or_default();
        let plan = if let Some(plans) = &self.plans {
            let names: Vec<String> = staged
                .iter()
                .map(|one| format!("{}.rpm", one.member.digest))
                .collect();
            let members: Vec<PlanMember<'_>> = staged
                .iter()
                .zip(&names)
                .map(|(one, staged_name)| PlanMember {
                    package: &one.member.package,
                    version: &one.member.version,
                    digest_hex: &one.member.digest,
                    staged_name,
                    staged: one.staged.bytes(),
                })
                .collect();
            Some(plans.write(&PlanRequest { members: &members })?)
        } else {
            let one = &staged[root];
            self.target
                .place(&one.member.package, &one.member.version, &one.staged)?;
            None
        };
        Ok(Installed {
            members: staged.into_iter().map(|one| one.member).collect(),
            root,
            plan,
        })
    }

    /// One member: its bytes, the kind of its signature, its detached signature, measured and checked; `required` marks a member that
    /// is not the asked offer (its name leads the detail of a refusal).
    fn stage(
        &self,
        trust: &SignatureTrust<'_>,
        admitted: &Admitted<'_>,
        required: bool,
    ) -> Result<StagedMember, Refused> {
        let (package, version) = (admitted.package(), admitted.version());
        let refused = |code: &'static str, detail: Option<&str>| {
            let detail = match (required, detail) {
                (true, Some(detail)) => Some(format!("{}: {detail}", package.as_str())),
                (true, None) => Some(package.as_str().to_owned()),
                (false, detail) => detail.map(str::to_owned),
            };
            Refused { code, detail }
        };
        let bytes = self
            .source
            .bytes(package, version)
            .ok_or_else(|| refused("no-bytes", None))?;
        let kind = admitted
            .file()
            .signature
            .as_ref()
            .filter(|signature| !signature.is_none())
            .map(|signature| signature.kind.as_str())
            .ok_or_else(|| refused("not-signed", None))?;
        let signature = self.source.signature(package, version);
        // The bytes are measured against the hash of the offer BEFORE the operator is asked.
        let staged = trust
            .stage(kind, bytes, signature, admitted.digest())
            .map_err(|reason| match reason.code() {
                "digest-mismatch" => refused("wrong-bytes", None),
                code => refused("not-signed", Some(code)),
            })?;
        Ok(StagedMember {
            member: InstalledMember {
                package: package.as_str().to_owned(),
                version: version.as_str().to_owned(),
                digest: admitted.digest().to_string(),
            },
            staged,
        })
    }
}
