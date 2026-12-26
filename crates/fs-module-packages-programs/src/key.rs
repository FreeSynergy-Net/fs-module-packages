//! The key of one job: "the same attempt", for every retry of the job.
//!
//! Pattern: Value Object (128 bits, text of 32 lower-case hex digits) and a Port ([`KeyMaker`]: the random source). The key is an
//! identity, not a secret: it proves nothing about the caller (the stamp does), and no claim of secrecy is made for it. The system
//! random source is the host's adapter; the kit has a counting one so rows are deterministic.

use std::fmt;

/// The key of one job, made once and kept in the job record; every retry of the job sends the same key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct JobKey(u128);

/// Why a text is no key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum JobKeyRefusal {
    /// Not exactly 32 characters.
    Length,
    /// A character that is not one of `0-9 a-f` (upper case is refused: one key has one text).
    Character,
}

impl JobKey {
    /// The key of 16 bytes of the random source.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(u128::from_be_bytes(bytes))
    }

    /// The key of its text (a job record read back from the store).
    ///
    /// # Errors
    /// Not 32 characters of `0-9 a-f`.
    pub fn parse(text: &str) -> Result<Self, JobKeyRefusal> {
        if text.len() != 32 {
            return Err(JobKeyRefusal::Length);
        }
        if !text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        {
            return Err(JobKeyRefusal::Character);
        }
        u128::from_str_radix(text, 16)
            .map(Self)
            .map_err(|_| JobKeyRefusal::Character)
    }

    /// The text of the key: 32 lower-case hex digits, leading zeros kept.
    #[must_use]
    pub fn text(&self) -> String {
        format!("{:032x}", self.0)
    }
}

impl fmt::Display for JobKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:032x}", self.0)
    }
}

/// The random source of the keys (the system random source in the host; a counting one in the kit).
pub trait KeyMaker {
    /// 16 fresh bytes.
    fn fresh(&self) -> [u8; 16];
}
