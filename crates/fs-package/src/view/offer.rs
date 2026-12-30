//! Pattern: Value object (read model) – the offer and its releases as the gates read them; see the module above for the
//! list of facts.

use super::{FileView, Name, Release, Target, ViewError};

/// Most releases of one offer.
pub const MAX_RELEASES: usize = 512;
/// Most files (one per target) of one release.
pub const MAX_FILES: usize = 64;
/// Most mirrors of one file.
pub const MAX_MIRRORS: usize = 16;
/// Most characters of an address.
pub const MAX_ADDRESS: usize = 2048;
/// Most characters of a free text fact (`kind`, `min_store`).
pub const MAX_TEXT: usize = 64;
/// Most offers one offer requires (a closure is bounded by the steps of one plan anyway: [`fs_core_os::MAX_STEPS`]).
pub const MAX_REQUIREMENTS: usize = fs_core_os::MAX_STEPS;

/// One offer: a package with its releases.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct OfferView {
    /// The package.
    pub name: Name,
    /// `fs:kind`; `None` when the entry names none (it counts as a program).
    pub kind: Option<String>,
    /// `fs:min-store` as written; `None` or empty when the offer asks for no version of the module.
    pub min_store: Option<String>,
    /// Newest first.
    pub releases: Vec<ReleaseView>,
    /// The offers that come with this one (`requires_offers` of the catalog: the Requires, for a program also the Recommends, of its
    /// package), each named by its offer id, in the order the catalog lists them, none twice. The closure (`crate::Closure`) resolves
    /// them; a name the source does not offer refuses the install, never a part of it.
    pub requires: Vec<Name>,
}

impl OfferView {
    /// An offer without kind, minimum or release.
    #[must_use]
    pub fn new(name: Name) -> Self {
        Self {
            name,
            kind: None,
            min_store: None,
            releases: Vec::new(),
            requires: Vec::new(),
        }
    }

    /// With the kind.
    ///
    /// # Errors
    /// [`ViewError::Text`] when the text is too long or has control characters.
    pub fn with_kind(mut self, kind: &str) -> Result<Self, ViewError> {
        self.kind = Some(text(kind)?);
        Ok(self)
    }

    /// With the minimum version of the module, as written.
    ///
    /// # Errors
    /// [`ViewError::Text`] when the text is too long or has control characters.
    pub fn with_min_store(mut self, wanted: &str) -> Result<Self, ViewError> {
        self.min_store = Some(text(wanted)?);
        Ok(self)
    }

    /// With one more required offer, after those before it.
    ///
    /// # Errors
    /// [`ViewError::Doubled`] when the name is required already, [`ViewError::TooMany`] beyond [`MAX_REQUIREMENTS`].
    pub fn with_requirement(mut self, offer: Name) -> Result<Self, ViewError> {
        if self.requires.contains(&offer) {
            return Err(ViewError::Doubled);
        }
        if self.requires.len() >= MAX_REQUIREMENTS {
            return Err(ViewError::TooMany);
        }
        self.requires.push(offer);
        Ok(self)
    }

    /// With one more release, older than those before it.
    ///
    /// # Errors
    /// [`ViewError::TooMany`] beyond [`MAX_RELEASES`].
    pub fn with_release(mut self, release: ReleaseView) -> Result<Self, ViewError> {
        if self.releases.len() >= MAX_RELEASES {
            return Err(ViewError::TooMany);
        }
        self.releases.push(release);
        Ok(self)
    }
}

/// One release and its files.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ReleaseView {
    /// The version as the publisher wrote it.
    pub version: Release,
    /// The files, at most one per target.
    pub files: Vec<FileView>,
}

impl ReleaseView {
    /// A release without files.
    #[must_use]
    pub fn new(version: Release) -> Self {
        Self {
            version,
            files: Vec::new(),
        }
    }

    /// With one more file.
    ///
    /// # Errors
    /// [`ViewError::TooMany`] beyond [`MAX_FILES`].
    pub fn with_file(mut self, file: FileView) -> Result<Self, ViewError> {
        if self.files.len() >= MAX_FILES {
            return Err(ViewError::TooMany);
        }
        self.files.push(file);
        Ok(self)
    }

    /// The file of this release for a target, if one exists.
    #[must_use]
    pub fn file(&self, target: &Target) -> Option<&FileView> {
        self.files.iter().find(|f| &f.target == target)
    }
}

/// A free text fact: bounded, without control characters.
pub(crate) fn text(text: &str) -> Result<String, ViewError> {
    if text.chars().count() > MAX_TEXT || text.chars().any(char::is_control) {
        return Err(ViewError::Text);
    }
    Ok(text.to_owned())
}
