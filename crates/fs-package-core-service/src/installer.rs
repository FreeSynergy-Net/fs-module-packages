//! Pattern: Template Method – the fixed order of one install: offer, gates, bytes, trusted keys, measure, signature operator, stage, place. Every step that
//! refuses ends the install with ONE [`Refused`]; nothing is placed before every step before it held.

use fs_core_os::PlanId;
use fs_core_value::CheckedName as _;
use fs_door_client::Verified;
use fs_package::{Gates, Machine, SignatureTrust};

use crate::plan_writer::{PlanRequest, PlanWriter};
use crate::ports::{InstallTarget, OfferSource, PlaceRefused, Signatures};
use crate::trusted_keys::TrustScope;

/// What an install did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    /// The package.
    pub package: String,
    /// The version that was placed.
    pub version: String,
    /// The digest of the placed bytes, as the offer names it.
    pub digest: String,
    /// The id of the install plan, when the install went by a plan (the helper installs); `None` when the target placed the package.
    pub plan: Option<PlanId>,
}

/// Why an install did not happen: a code word for the answer and a detail for people.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    /// The code word of the refusal (`not-offered`, `gates-refused`, ...).
    pub code: &'static str,
    /// The detail: the first reason of the gates, the refusal of the system.
    pub detail: Option<String>,
}

impl Refused {
    pub(crate) fn new(code: &'static str) -> Self {
        Self { code, detail: None }
    }

    pub(crate) fn with(code: &'static str, detail: String) -> Self {
        Self {
            code,
            detail: Some(detail),
        }
    }
}

impl From<PlaceRefused> for Refused {
    fn from(refused: PlaceRefused) -> Self {
        Self::with(
            "place-refused",
            format!("{}: {}", refused.code, refused.detail),
        )
    }
}

/// The install of one offer by name, over its ports.
pub struct Installer {
    gates: Gates,
    machine: Machine,
    source: Box<dyn OfferSource>,
    signatures: Signatures,
    target: Box<dyn InstallTarget>,
    plans: Option<PlanWriter>,
}

impl Installer {
    /// An installer: the gates and the machine they judge for, the source of offers, what the signature is checked with and the
    /// target.
    #[must_use]
    pub fn new(
        gates: Gates,
        machine: Machine,
        source: Box<dyn OfferSource>,
        signatures: Signatures,
        target: Box<dyn InstallTarget>,
    ) -> Self {
        Self {
            gates,
            machine,
            source,
            signatures,
            target,
            plans: None,
        }
    }

    /// The install goes by a plan: after the verify the plan is written (and signed by the person) INSTEAD of the target placing the
    /// package; the helper installs from it.
    #[must_use]
    pub fn with_plans(mut self, plans: PlanWriter) -> Self {
        self.plans = Some(plans);
        self
    }

    /// Installs the offer `name` for the caller of `call` (the trusted keys are read with its stamp).
    ///
    /// # Errors
    /// [`Refused`]: `not-offered`, `gates-refused` (detail: the first gate and reason), `no-bytes`, `not-trusted` (detail: the code of
    /// [`crate::trusted_keys::TrustRefusal`]: nobody is trusted), `wrong-bytes` (not the hash the offer names), `not-signed`,
    /// `place-refused`, and with plans `plan-refused`, `plan-declined`, `plan-pending`, `plan-not-written`.
    pub fn install(&self, call: &Verified, name: &str) -> Result<Installed, Refused> {
        let offer = self
            .source
            .offer(name)
            .ok_or_else(|| Refused::new("not-offered"))?;
        let admitted = self
            .gates
            .judge(&offer, &self.machine)
            .map_err(|refusals| {
                let first = refusals.all().first();
                Refused {
                    code: "gates-refused",
                    detail: first.map(|r| format!("{}: {}", r.gate, r.reason.code())),
                }
            })?;
        let bytes = self
            .source
            .bytes(admitted.package(), admitted.version())
            .ok_or_else(|| Refused::new("no-bytes"))?;
        let kind = admitted
            .file()
            .signature
            .as_ref()
            .filter(|signature| !signature.is_none())
            .map(|signature| signature.kind.as_str())
            .ok_or_else(|| Refused::new("not-signed"))?;
        let signature = self
            .source
            .signature(admitted.package(), admitted.version());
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
        // The bytes are measured against the hash of the offer BEFORE the operator is asked.
        let staged = trust
            .stage(kind, bytes, signature, admitted.digest())
            .map_err(|reason| match reason.code() {
                "digest-mismatch" => Refused::new("wrong-bytes"),
                code => Refused::with("not-signed", code.to_owned()),
            })?;
        let digest = admitted.digest().to_string();
        let (package, version) = (admitted.package().as_str(), admitted.version().as_str());
        let plan = if let Some(plans) = &self.plans {
            let staged_name = format!("{digest}.rpm");
            Some(plans.write(&PlanRequest {
                package,
                version,
                digest_hex: &digest,
                staged_name: &staged_name,
                staged: staged.bytes(),
            })?)
        } else {
            self.target.place(package, version, &staged)?;
            None
        };
        Ok(Installed {
            package: package.to_owned(),
            version: version.to_owned(),
            digest,
            plan,
        })
    }
}
