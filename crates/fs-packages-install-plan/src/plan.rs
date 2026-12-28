//! The record of one install and its one reader.
//!
//! Pattern: Parse, don't validate - the serde struct is private and closed (`deny_unknown_fields`), and [`InstallPlan`] is made only from
//! the bytes of a verified plan. No `flatten`, no untagged enum, no default: a key that is missing is a refusal.

use fs_core_value::{CheckedName as _, PackageName, Version};
use fs_format_toml::parse_toml;
use fs_os_contract::{PackageSystemName, PlanId, RepoId};
use serde::Deserialize;

use crate::{PLAN_FORMAT, PLAN_MAX, PlanRefusalReason, PlanRefused, StagedDigest, StagedName};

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
    source: String,
    digest: String,
    staged: String,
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
    source: RepoId,
    digest: StagedDigest,
    staged: StagedName,
}

impl InstallPlan {
    /// Reads the bytes of a plan the DOOR verified (signed by a key of the role `plan`) into the record, once. `id` is the id the door
    /// checked and the prompt named; the bytes must be its content address. The signature is the door's to judge: nothing here checks one.
    ///
    /// # Errors
    /// [`PlanRefused`] (one equal answer outward; the reason is for the audit): the bytes do not fit the closed format, their content address is
    /// not `id`, or a value is no value of its type.
    pub fn read(id: PlanId, bytes: &[u8]) -> Result<Self, PlanRefused> {
        if bytes.len() > PLAN_MAX {
            return Err(PlanRefused::because(PlanRefusalReason::NotThisFormat));
        }
        let text = std::str::from_utf8(bytes)
            .map_err(|_| PlanRefused::because(PlanRefusalReason::NotThisFormat))?;
        Self::from_text(text, id)
    }

    /// The reading itself, on text and the id that was verified (the rows call it with texts).
    pub(crate) fn from_text(text: &str, verified: PlanId) -> Result<Self, PlanRefused> {
        let file: PlanFile = parse_toml(text, PLAN_FORMAT)
            .map_err(|_| PlanRefused::because(PlanRefusalReason::NotThisFormat))?;
        // the id is the content address of exactly these bytes: a plan under another id is not the plan the prompt named
        if PlanId::of_plan(text.as_bytes()) != verified {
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
        let source = RepoId::parse(&file.source)
            .ok_or(PlanRefused::because(PlanRefusalReason::BadSource))?;
        let digest = StagedDigest::from_hex(&file.digest)
            .ok_or(PlanRefused::because(PlanRefusalReason::BadDigest))?;
        let staged = StagedName::parse(&file.staged)
            .ok_or(PlanRefused::because(PlanRefusalReason::BadStagedName))?;
        Ok(Self {
            id,
            package,
            version,
            system,
            source,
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

    /// The repository the package comes from (the source the door verified at staging).
    #[must_use]
    pub const fn source(&self) -> &RepoId {
        &self.source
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
