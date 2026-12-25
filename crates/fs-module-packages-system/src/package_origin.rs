//! Pattern: Value Object - where an installed package came from ([`Origin`]): what its signatures claim and which repository the
//! system says it came from; the answer of `package.origin`.
//!
//! The ids are newtypes checked once at the edge ([`KeyId`], [`Fingerprint`], [`RepoId`]), never raw text.
//!
//! Honest limit: a signature id read from the header of an installed package is an UNVERIFIED claim (a package installed with the
//! signature check off can carry any id). An origin only selects which packages may be OFFERED an update; the security stays the
//! update's own signed fetch and verify. The repository is a hint a person can edit and never decides.

use std::fmt;

fn lower_hex(text: &str, lengths: &[usize]) -> Option<String> {
    let fits = lengths.contains(&text.len())
        && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    fits.then(|| text.to_owned())
}

/// The 64-bit id of an `OpenPGP` key: exactly 16 lower-case hex digits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyId(String);

impl KeyId {
    /// `None` unless `text` is exactly 16 lower-case hex digits.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        lower_hex(text, &[16]).map(Self)
    }

    /// The 16 digits.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for KeyId {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        to.write_str(&self.0)
    }
}

/// The full fingerprint of an `OpenPGP` key: 40 (version 4) or 64 (version 6) lower-case hex digits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fingerprint(String);

impl Fingerprint {
    /// `None` unless `text` is 40 or 64 lower-case hex digits.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        lower_hex(text, &[40, 64]).map(Self)
    }

    /// The digits.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The 64-bit id the header of a version 4 signature names: the LAST 16 digits of a 40-digit fingerprint. A 64-digit (version 6)
    /// fingerprint has none here: by RFC 9580 its key id is the FIRST 64 bits, and a version 6 signer is matched only by the full
    /// fingerprint, never by a short id.
    #[must_use]
    pub fn key_id(&self) -> Option<KeyId> {
        (self.0.len() == 40).then(|| KeyId(self.0[24..].to_owned()))
    }
}

impl fmt::Display for Fingerprint {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        to.write_str(&self.0)
    }
}

/// The id of the repository the system says a package came from. Never empty, no white space, no leading `-`; a hint only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoId(String);

impl RepoId {
    /// `None` for text that is no repository id (at most 128 characters of letters, digits and `._:-`).
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let fits = |c: char| c.is_ascii_alphanumeric() || "._:-".contains(c);
        let usable = !text.is_empty()
            && text.len() <= 128
            && !text.starts_with('-')
            && text.chars().all(fits);
        usable.then(|| Self(text.to_owned()))
    }

    /// The id.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What ONE signature of an installed package names of its signer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignatureClaim {
    /// Only the 64-bit key id (a version 4 header).
    KeyId(KeyId),
    /// The full fingerprint (a version 6 signature).
    Fingerprint(Fingerprint),
}

impl SignatureClaim {
    /// Whether this claim names `signer`: a fingerprint must equal it in FULL; a key id only when the signer has a 40-digit fingerprint and it equals the last 16 digits of it (a version 6 signer matches only in full).
    #[must_use]
    pub fn names(&self, signer: &Fingerprint) -> bool {
        match self {
            Self::KeyId(id) => signer.key_id().as_ref() == Some(id),
            Self::Fingerprint(full) => full == signer,
        }
    }
}

/// Where an installed package came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    /// Nothing is known (or the system could not be asked): never matches anything.
    Unknown,
    /// What the system told. `signatures` is every signature of the package (several are possible); `repo` is the hint.
    Known {
        /// Every signature claim read; may be empty when only a repository is known.
        signatures: Vec<SignatureClaim>,
        /// The repository the system names, a hint that never decides.
        repo: Option<RepoId>,
    },
}

impl Origin {
    /// Whether ANY signature names `signer` (the catalog source's full fingerprint). Unknown and a repository alone never do.
    #[must_use]
    pub fn signed_by(&self, signer: &Fingerprint) -> bool {
        match self {
            Self::Unknown => false,
            Self::Known { signatures, .. } => signatures.iter().any(|claim| claim.names(signer)),
        }
    }

    /// The answer of `package.origin`: `unknown`, or `known` followed by `key:<16 hex>`, `fingerprint:<hex>` and `repo:<id>` words.
    #[must_use]
    pub fn reply(&self) -> String {
        let Self::Known { signatures, repo } = self else {
            return "unknown".to_owned();
        };
        let mut words = vec!["known".to_owned()];
        for claim in signatures {
            words.push(match claim {
                SignatureClaim::KeyId(id) => format!("key:{id}"),
                SignatureClaim::Fingerprint(full) => format!("fingerprint:{full}"),
            });
        }
        words.extend(repo.iter().map(|repo| format!("repo:{}", repo.as_str())));
        words.join(" ")
    }

    /// Reads a [`Origin::reply`] back. Anything that does not parse exactly is [`Origin::Unknown`], never a guess.
    #[must_use]
    pub fn from_reply(text: &str) -> Self {
        let mut words = text.split(' ');
        if words.next() != Some("known") {
            return Self::Unknown;
        }
        let (mut signatures, mut repo) = (Vec::new(), None);
        for word in words {
            let claim = match word.split_once(':') {
                Some(("key", id)) => KeyId::parse(id).map(SignatureClaim::KeyId),
                Some(("fingerprint", full)) => {
                    Fingerprint::parse(full).map(SignatureClaim::Fingerprint)
                }
                Some(("repo", id)) if repo.is_none() => {
                    repo = RepoId::parse(id);
                    if repo.is_none() {
                        return Self::Unknown;
                    }
                    continue;
                }
                _ => None,
            };
            match claim {
                Some(claim) => signatures.push(claim),
                None => return Self::Unknown,
            }
        }
        Self::Known { signatures, repo }
    }
}
