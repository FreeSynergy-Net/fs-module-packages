//! Pattern: State (typestate) – the last step before the command: a [`Checked`] becomes a [`Ready`] only when the
//! catalog as it is NOW still says the same. A download takes time; a release may have been withdrawn meanwhile.

use fs_kernel_catalogs::software::{Offer, PackageName, Release};
use fs_kernel_signing::{Digest, Fingerprint};

use crate::{Checked, Gates, Held, Machine, Reason, Shelf, Stop};

/// What a command to the system names, with the bytes waiting on the shelf. Not copyable; dropping it takes the
/// bytes off the shelf. The command itself (`package.install`, `package.update`) is made by `fs-package-service` from
/// this value and from nothing else, and sent at once.
///
/// ```compile_fail
/// fn twice(r: fs_package::Ready) -> (fs_package::Ready, fs_package::Ready) {
///     (r.clone(), r)
/// }
/// ```
#[derive(Debug)]
#[must_use = "dropping it takes the bytes off the shelf"]
pub struct Ready {
    package: PackageName,
    version: Release,
    digest: Digest,
    signer: Fingerprint,
    held: Held,
}

impl Checked {
    /// Judges `now` – the offer of this package as the catalog says it at this moment, read again by the caller –
    /// with the same gates, and puts the bytes on the shelf only when the gates choose the same package, version,
    /// hash and signature as before.
    ///
    /// # Errors
    /// `catalog-changed` (a refusal now, or another file), `stage-full`, `already-staged`. The bytes are dropped.
    pub fn confirm(
        self,
        now: &Offer,
        gates: &Gates,
        machine: &Machine,
        onto: &Shelf,
    ) -> Result<Ready, Stop> {
        let Self {
            package,
            version,
            digest,
            signature,
            staged,
        } = self;
        let changed = || Reason::new("catalog-changed");
        let again = gates.judge(now, machine).map_err(|refusals| {
            let first = refusals.all().first();
            first.map_or_else(changed, |r| changed().with(r.reason.code()))
        })?;
        if again.package() != &package
            || again.version() != &version
            || again.digest() != &digest
            || again.artifact().signature != signature
        {
            return Err(changed());
        }
        let signer = staged.verified().fingerprint().clone();
        Ok(Ready {
            package,
            version,
            digest,
            signer,
            held: onto.put(staged)?,
        })
    }
}

impl Ready {
    /// The record of the command.
    #[must_use]
    pub fn package(&self) -> &PackageName {
        &self.package
    }

    /// The version as the publisher wrote it.
    #[must_use]
    pub fn version(&self) -> &Release {
        &self.version
    }

    /// The hash under which the bytes wait.
    #[must_use]
    pub fn digest(&self) -> &Digest {
        &self.digest
    }

    /// Fingerprint of the key that signed the file.
    #[must_use]
    pub fn signer(&self) -> &str {
        self.signer.as_str()
    }

    /// The checked bytes: what may be read before the system gets the command (`fs-os-rpm`'s requires question).
    #[must_use]
    pub fn staged(&self) -> &fs_kernel_signing::Staged {
        self.held.staged()
    }

    /// The guard of the bytes (to cancel while the system works with them).
    #[must_use]
    pub fn held(&self) -> &Held {
        &self.held
    }
}
