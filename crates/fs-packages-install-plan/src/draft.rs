//! The writer side of the plan: the one place that renders the file.
//!
//! Pattern: Builder with a self-check - a [`PlanDraft`] holds the typed values, renders the ONE canonical text (keys in a fixed order, the
//! `format` key first, one per line, every value a plain string made from a checked type, so no quote or newline can occur in one), reads
//! its own output back through the reader (a plan the helper would refuse is never written) and names the id of the bytes
//! ([`fs_os_contract::PlanId::of_plan`]). The caller signs EXACTLY [`PlanBytes::bytes`] and names [`PlanBytes::id`] to the prompt; the
//! bytes are never edited, re-rendered or rewritten after the id is named.

use fs_core_value::{PackageName, Version};
use fs_os_contract::{PackageSystemName, PlanId, RepoId};

use crate::{InstallPlan, PLAN_FORMAT, PlanRefusalReason, PlanRefused, StagedDigest, StagedName};

/// The longest plan the door signs and the helper reads (the door's `MAX_PLAN`).
pub const PLAN_MAX: usize = 64 * 1024;

/// The values of one install, before they are a file.
#[derive(Clone, Debug)]
pub struct PlanDraft {
    package: PackageName,
    version: Version,
    system: PackageSystemName,
    source: RepoId,
    digest: StagedDigest,
    staged: StagedName,
}

/// The bytes of a final plan and the id they have. Made only by [`PlanDraft::render`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanBytes {
    bytes: Vec<u8>,
    id: PlanId,
}

impl PlanBytes {
    /// The exact bytes to hand to the door to sign, and to write under the id.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The id of exactly these bytes: the argument of the prompt and the name of the plan files.
    #[must_use]
    pub const fn id(&self) -> PlanId {
        self.id
    }
}

impl PlanDraft {
    /// The draft of the install of `package` `version` with `system`, from the repository `source`, from the staged file `staged` whose SHA-256 is `digest`.
    #[must_use]
    pub const fn new(
        package: PackageName,
        version: Version,
        system: PackageSystemName,
        source: RepoId,
        digest: StagedDigest,
        staged: StagedName,
    ) -> Self {
        Self {
            package,
            version,
            system,
            source,
            digest,
            staged,
        }
    }

    /// Renders the plan, checks that the reader takes it, and names its id.
    ///
    /// # Errors
    /// [`PlanRefused`]: the package system is not one the helper installs with, or the text is not what the reader takes, or it is longer than
    /// [`PLAN_MAX`]. Nothing is returned then.
    pub fn render(&self) -> Result<PlanBytes, PlanRefused> {
        use fs_core_value::CheckedName as _;
        let text = format!(
            "format = \"{PLAN_FORMAT}\"\npackage = \"{}\"\nversion = \"{}\"\nsystem = \"{}\"\nsource = \"{}\"\ndigest = \"{}\"\nstaged = \"{}\"\n",
            self.package.as_str(),
            self.version,
            self.system.as_str(),
            self.source.as_str(),
            self.digest.to_hex(),
            self.staged.as_str(),
        );
        if text.len() > PLAN_MAX {
            return Err(PlanRefused::because(PlanRefusalReason::NotThisFormat));
        }
        let bytes = text.into_bytes();
        let id = PlanId::of_plan(&bytes);
        // the helper must take it: the same reader, over the same bytes, under the id they have
        let read = InstallPlan::from_text(
            std::str::from_utf8(&bytes)
                .map_err(|_| PlanRefused::because(PlanRefusalReason::NotThisFormat))?,
            id,
        )?;
        if read.package() != &self.package || read.digest() != &self.digest {
            return Err(PlanRefused::because(PlanRefusalReason::NotThisFormat));
        }
        Ok(PlanBytes { bytes, id })
    }
}
