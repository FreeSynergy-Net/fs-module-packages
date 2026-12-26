//! Pattern: Value object (capability token) – the proof that every gate was asked and none said no.

use fs_kernel_signing::Digest;

use crate::OfferView;
use crate::view::{FileView, Name, Release, ReleaseView};

/// One file of one package that passed the gates. Only [`Gates::judge`](crate::Gates::judge) makes one; the install
/// flow asks for this value, so "install without asking the gates" does not type-check. It is NOT `Verified`:
/// nothing was downloaded or measured yet (see the chain in the crate documentation).
///
/// It serves ONCE and only as long as the offer it was judged on: it cannot be copied, the step that uses it takes it
/// by value, and it borrows the offer.
///
/// ```compile_fail
/// fn twice(a: fs_package::Admitted<'_>) -> (fs_package::Admitted<'_>, fs_package::Admitted<'_>) {
///     (a.clone(), a)
/// }
/// ```
///
/// ```compile_fail
/// fn keep(a: fs_package::Admitted<'_>) -> fs_package::Admitted<'static> {
///     a
/// }
/// ```
///
/// The borrow does not know a catalog that was read again into a new offer. Whoever waits (a long download) judges
/// the current offer once more before the command and compares the digest.
#[derive(Debug, PartialEq, Eq)]
#[must_use = "an admission that is not used installs nothing"]
pub struct Admitted<'o> {
    offer: &'o OfferView,
    release: &'o ReleaseView,
    file: &'o FileView,
}

impl<'o> Admitted<'o> {
    pub(crate) fn new(offer: &'o OfferView, release: &'o ReleaseView, file: &'o FileView) -> Self {
        Self {
            offer,
            release,
            file,
        }
    }

    /// The package.
    #[must_use]
    pub fn package(&self) -> &Name {
        &self.offer.name
    }

    /// The version.
    #[must_use]
    pub fn version(&self) -> &Release {
        &self.release.version
    }

    /// The chosen file as the offer describes it: where it is, how big, which signature.
    #[must_use]
    pub fn file(&self) -> &FileView {
        self.file
    }

    /// The hash the file must have.
    #[must_use]
    pub fn digest(&self) -> &Digest {
        &self.file.digest
    }
}
