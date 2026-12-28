//! Pattern: Value object – one file of one release: which package, version and target it says it is, its hash, its
//! signature and the places it can be fetched from.

use fs_kernel_signing::{Digest, SignatureKind};

use super::offer::{MAX_ADDRESS, MAX_MIRRORS};
use super::{Format, Name, Release, Target, ViewError};

/// Whether a mirror holds the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MirrorState {
    /// The file is there and may be fetched.
    Live,
    /// Announced, not there yet.
    Pending,
    /// Refused by the destination.
    Rejected,
}

impl MirrorState {
    /// May a download use it?
    #[must_use]
    pub fn offered(self) -> bool {
        matches!(self, Self::Live)
    }
}

/// One place of the file.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct MirrorView {
    /// The address; may be empty or have a scheme nobody serves (the download then has no mirror).
    pub url: String,
    /// Whether it holds the file.
    pub state: MirrorState,
}

impl MirrorView {
    /// A mirror.
    ///
    /// # Errors
    /// [`ViewError::Address`] when the address is too long or has control characters.
    pub fn new(url: &str, state: MirrorState) -> Result<Self, ViewError> {
        Ok(Self {
            url: address(url)?,
            state,
        })
    }
}

/// The signature a file names.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SignatureView {
    /// How it is checked; the kind `none` says there is no signature.
    pub kind: SignatureKind,
    /// Where the detached signature is, when there is one.
    pub url: Option<String>,
}

impl SignatureView {
    /// A signature of this kind, detached at this address if any.
    ///
    /// # Errors
    /// [`ViewError::Address`] when the address is too long or has control characters.
    pub fn new(kind: SignatureKind, url: Option<&str>) -> Result<Self, ViewError> {
        Ok(Self {
            kind,
            url: url.map(address).transpose()?,
        })
    }
}

/// One file of one release.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct FileView {
    /// The package the file says it is of.
    pub package: Name,
    /// The release the file says it is of.
    pub version: Release,
    /// The target the file is built for.
    pub target: Target,
    /// The hash the file must have.
    pub digest: Digest,
    /// Its size in bytes.
    pub size: u64,
    /// The format word of the bytes (`fs:format`); `None` when the offer does not say (the install then refuses: the media type, the ending and
    /// the backend come from the format directory by this word).
    pub format: Option<Format>,
    /// The signature; `None` for an unsigned file.
    pub signature: Option<SignatureView>,
    /// Where to fetch it.
    pub mirrors: Vec<MirrorView>,
}

impl FileView {
    /// An unsigned file without mirrors.
    #[must_use]
    pub fn new(package: Name, version: Release, target: Target, digest: Digest, size: u64) -> Self {
        Self {
            package,
            version,
            target,
            digest,
            size,
            format: None,
            signature: None,
            mirrors: Vec::new(),
        }
    }

    /// With the format word of its bytes.
    #[must_use]
    pub fn with_format(mut self, format: Format) -> Self {
        self.format = Some(format);
        self
    }

    /// With its signature.
    #[must_use]
    pub fn signed(mut self, signature: SignatureView) -> Self {
        self.signature = Some(signature);
        self
    }

    /// With one more mirror.
    ///
    /// # Errors
    /// [`ViewError::TooMany`] beyond [`MAX_MIRRORS`].
    pub fn with_mirror(mut self, mirror: MirrorView) -> Result<Self, ViewError> {
        if self.mirrors.len() >= MAX_MIRRORS {
            return Err(ViewError::TooMany);
        }
        self.mirrors.push(mirror);
        Ok(self)
    }
}

fn address(url: &str) -> Result<String, ViewError> {
    if url.chars().count() > MAX_ADDRESS || url.chars().any(char::is_control) {
        return Err(ViewError::Address);
    }
    Ok(url.to_owned())
}
