//! The record of one install and its one reader.
//!
//! Pattern: Parse, don't validate - the serde struct is private and closed (`deny_unknown_fields`), and [`InstallPlan`] is made only from
//! the bytes of a verified plan. No `flatten`, no untagged enum, no default: a key that is missing is a refusal.

use fs_core_door_signing::{PLAN_FORMAT, VerifiedPlan, parse_toml};
use fs_core_os::{PackageSystemName, PlanId};
use fs_core_value::{CheckedName as _, Digest, PackageName, Version};
use serde::Deserialize;
use sha2::{Digest as _, Sha256};

use crate::{PlanRefusalReason, PlanRefused, StagedDigest, StagedName};

/// The keys of the file, as text (typed after the read).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlanFile {
    // read by `parse_toml` (the first key, with its value); here it only has to be a known key
    #[expect(dead_code, reason = "checked by parse_toml before the struct is read")]
    format: String,
    package: String,
    version: String,
    system: String,
    digest: String,
    staged: String,
}

/// The domain word of the id: the plan format and a zero byte, so a digest of a plan is never the digest of anything else.
const ID_DOMAIN: &[u8] = b"fs-install-plan/1\0";

/// The id of a plan: the SHA-256 of the domain word and the EXACT bytes of the plan file, 64 lowercase hex digits as a `PlanId`. The service
/// writes the id after the plan is final (and never rewrites a file under an id), the door signs these bytes, the prompt names this id, and the
/// helper recomputes it from the bytes it verified.
#[must_use]
pub fn content_id(plan: &[u8]) -> PlanId {
    let mut hasher = Sha256::new();
    hasher.update(ID_DOMAIN);
    hasher.update(plan);
    PlanId::from_digest(Digest::from_bytes(hasher.finalize().into()))
}

/// The one package system the helper installs with so far: `deb` has no root-side signature check (`dpkg -i` verifies nothing), so it
/// has no plan.
const INSTALL_SYSTEM: &str = "rpm";

/// The plan of one install: which package, from which staged file, with which package system. Typed values only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallPlan {
    id: PlanId,
    package: PackageName,
    version: Version,
    system: PackageSystemName,
    digest: StagedDigest,
    staged: StagedName,
}

impl InstallPlan {
    /// Reads the verified bytes into the record, once.
    ///
    /// # Errors
    /// [`PlanRefused`] (one equal answer outward; the reason is for the audit): the bytes do not fit the closed format, their content address is
    /// not the id the verifier checked, or a value is no value of its type.
    pub fn from_verified(plan: &VerifiedPlan) -> Result<Self, PlanRefused> {
        let text = std::str::from_utf8(plan.bytes())
            .map_err(|_| PlanRefused::because(PlanRefusalReason::NotThisFormat))?;
        Self::from_text(text, plan.id())
    }

    /// The reading itself, on text and the id that was verified (the rows call it with texts).
    pub(crate) fn from_text(text: &str, verified: PlanId) -> Result<Self, PlanRefused> {
        let file: PlanFile = parse_toml(text, PLAN_FORMAT)
            .map_err(|_| PlanRefused::because(PlanRefusalReason::NotThisFormat))?;
        // the id is the content address of exactly these bytes: a plan under another id is not the plan the prompt named
        if content_id(text.as_bytes()) != verified {
            return Err(PlanRefused::because(PlanRefusalReason::WrongPlanId));
        }
        let id = verified;
        let package = PackageName::parse(&file.package)
            .map_err(|_| PlanRefused::because(PlanRefusalReason::BadPackage))?;
        let version = Version::parse(&file.version)
            .map_err(|_| PlanRefused::because(PlanRefusalReason::BadVersion))?;
        let system = PackageSystemName::parse(&file.system)
            .ok()
            .filter(|system| system.as_str() == INSTALL_SYSTEM)
            .ok_or(PlanRefused::because(PlanRefusalReason::BadSystem))?;
        let digest = StagedDigest::from_hex(&file.digest)
            .ok_or(PlanRefused::because(PlanRefusalReason::BadDigest))?;
        let staged = StagedName::parse(&file.staged)
            .ok_or(PlanRefused::because(PlanRefusalReason::BadStagedName))?;
        Ok(Self {
            id,
            package,
            version,
            system,
            digest,
            staged,
        })
    }

    /// The id of the plan (the one the helper was started with).
    #[must_use]
    pub const fn id(&self) -> PlanId {
        self.id
    }

    /// The package.
    #[must_use]
    pub const fn package(&self) -> &PackageName {
        &self.package
    }

    /// Its version.
    #[must_use]
    pub const fn version(&self) -> &Version {
        &self.version
    }

    /// The package system to install with.
    #[must_use]
    pub const fn system(&self) -> &PackageSystemName {
        &self.system
    }

    /// The SHA-256 of the staged file.
    #[must_use]
    pub const fn digest(&self) -> &StagedDigest {
        &self.digest
    }

    /// The name of the staged file in the private place of the plans.
    #[must_use]
    pub const fn staged(&self) -> &StagedName {
        &self.staged
    }
}
