//! Pattern: Template Method – the fixed order of one install: offer, gates, bytes, measure, signature, stage, place. Every step that
//! refuses ends the install with ONE [`Refused`]; nothing is placed before every step before it held.

use std::path::Path;
use std::sync::Arc;

use fs_kernel_signing::CheckedName as _;
use fs_kernel_signing::{Digest, Purpose, Staged, Verifier, VerifyRequest};
use fs_package::{Gates, Machine};

use crate::ports::{InstallTarget, OfferSource, PlaceRefused};

/// What an install did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    /// The package.
    pub package: String,
    /// The version that was placed.
    pub version: String,
    /// The digest of the placed bytes, as the offer names it.
    pub digest: String,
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
    fn new(code: &'static str) -> Self {
        Self { code, detail: None }
    }

    fn with(code: &'static str, detail: String) -> Self {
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
    signature: Arc<dyn Verifier>,
    target: Box<dyn InstallTarget>,
}

impl Installer {
    /// An installer: the gates and the machine they judge for, the source of offers, the signature port and the target.
    #[must_use]
    pub fn new(
        gates: Gates,
        machine: Machine,
        source: Box<dyn OfferSource>,
        signature: Arc<dyn Verifier>,
        target: Box<dyn InstallTarget>,
    ) -> Self {
        Self {
            gates,
            machine,
            source,
            signature,
            target,
        }
    }

    /// Installs the offer `name`.
    ///
    /// # Errors
    /// [`Refused`]: `not-offered`, `gates-refused` (detail: the first gate and reason), `no-bytes`, `wrong-bytes` (not the hash the
    /// offer names), `not-signed`, `place-refused`.
    pub fn install(&self, name: &str) -> Result<Installed, Refused> {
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
        let digest = Digest::of(&bytes);
        if digest.as_str() != admitted.digest().to_string() {
            return Err(Refused::new("wrong-bytes"));
        }
        let purpose = Purpose::parse("package").map_err(|_| Refused::new("not-signed"))?;
        let proof = self
            .signature
            .verify(&VerifyRequest::new(
                Path::new("offered-file"),
                &digest,
                &purpose,
            ))
            .map_err(|_| Refused::new("not-signed"))?;
        let staged = Staged::new(proof, bytes).map_err(|_| Refused::new("wrong-bytes"))?;
        let (package, version) = (admitted.package().as_str(), admitted.version().as_str());
        self.target.place(package, version, &staged)?;
        Ok(Installed {
            package: package.to_owned(),
            version: version.to_owned(),
            digest: digest.as_str().to_owned(),
        })
    }
}
