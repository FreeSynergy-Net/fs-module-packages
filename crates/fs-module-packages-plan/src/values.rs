//! The two values of a plan that are not package values: the digest of the staged file and its name in the private place.
//!
//! Pattern: Value Object - each is made by one parse and holds nothing else.

use std::fmt::Write as _;

/// The SHA-256 digest of the staged file: exactly the bytes the door verified.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct StagedDigest([u8; 32]);

impl StagedDigest {
    /// The digest of 64 lowercase hex digits; `None` for anything else (upper case and other lengths included).
    #[must_use]
    pub fn from_hex(text: &str) -> Option<Self> {
        if text.len() != 64 {
            return None;
        }
        let mut bytes = [0_u8; 32];
        for (slot, pair) in bytes.iter_mut().zip(text.as_bytes().as_chunks::<2>().0) {
            *slot = (nibble(pair[0])? << 4) | nibble(pair[1])?;
        }
        Some(Self(bytes))
    }

    /// The digest of these 32 bytes (the SHA-256 the verifying side computed over the staged file).
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// The 32 bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// The 64 lowercase hex digits (for the audit line).
    #[must_use]
    pub fn to_hex(&self) -> String {
        self.0
            .iter()
            .fold(String::with_capacity(64), |mut text, byte| {
                let _ = write!(text, "{byte:02x}");
                text
            })
    }
}

const fn nibble(digit: u8) -> Option<u8> {
    match digit {
        b'0'..=b'9' => Some(digit - b'0'),
        b'a'..=b'f' => Some(digit - b'a' + 10),
        _ => None,
    }
}

impl std::fmt::Debug for StagedDigest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "StagedDigest({:02x}{:02x}..)", self.0[0], self.0[1])
    }
}

/// The name of the staged file inside the private place of the plans: 1 to 128 of `a-z 0-9 . _ -`, not starting with `.` or `-`, no
/// separator. It is a NAME, never a path: the helper opens it relative to the private folder it judged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StagedName(String);

impl StagedName {
    /// The name; `None` when it is no plain file name.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let plain =
            |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-');
        let usable = !text.is_empty()
            && text.len() <= 128
            && !text.starts_with(['.', '-'])
            && text.chars().all(plain);
        usable.then(|| Self(text.to_owned()))
    }

    /// The name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
