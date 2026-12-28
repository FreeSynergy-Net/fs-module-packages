//! Pattern: Value object (Newtype) – the media type of a file the offer names (`application/x-rpm`, `application/vnd.debian.binary-package`):
//! the format of the bytes, checked once. The ending of the staged file and the choice of the backend come FROM it (format directory), never
//! from code that guesses.

use super::ViewError;

/// The longest media type taken (RFC 6838 allows 127 + 1 + 127; the view takes far less).
const MAX: usize = 100;

/// A media type `type/subtype`, lower case, plain characters only; no parameters.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MediaType(String);

impl MediaType {
    /// A media type.
    ///
    /// # Errors
    /// [`ViewError::MediaType`] when the text is not `type/subtype` of plain lower-case characters.
    pub fn new(text: &str) -> Result<Self, ViewError> {
        let text = text.trim();
        let plain = |c: char| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '+' | '-' | '_')
        };
        let part_ok = |p: &str| {
            !p.is_empty()
                && p.chars().all(plain)
                && p.starts_with(|c: char| c.is_ascii_alphanumeric())
        };
        let ok = text.len() <= MAX
            && text
                .split_once('/')
                .is_some_and(|(kind, sub)| part_ok(kind) && part_ok(sub));
        if ok {
            Ok(Self(text.to_owned()))
        } else {
            Err(ViewError::MediaType)
        }
    }

    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
