//! What an elevated run said, for people only.
//!
//! Pattern: Value Object - a bounded, cleaned tail of the output of one elevated run. It has a display and nothing else: no
//! `as_str`, no parser, no `PartialEq` on the text, so no machine can match on it (rule of the advisors, 24.12.2026). The exit code
//! is a separate typed value. Capture is through a pipe into a [`TailBuffer`] in memory (no file, no run folder); the bound holds
//! WHILE reading, never read-all-then-cut.

use std::fmt;

/// The most lines a detail keeps (the last ones). A code ceiling: a caller's bound is cut down to it.
pub const MAX_LINES: usize = 40;
/// The most bytes a detail keeps (the last ones). A code ceiling.
pub const MAX_BYTES: usize = 4096;
/// The most bytes a [`TailBuffer`] holds while reading: more than the detail keeps, so cleaning cannot cut a line in the middle.
pub const BUFFER_BYTES: usize = 4 * MAX_BYTES;

/// Pattern: Value Object - the last bytes of a stream, bounded WHILE it is read.
#[derive(Clone, Debug, Default)]
pub struct TailBuffer {
    kept: Vec<u8>,
    cut: bool,
}

impl TailBuffer {
    /// An empty buffer.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds `chunk`; what falls out of the last [`BUFFER_BYTES`] is dropped at once.
    pub fn push(&mut self, chunk: &[u8]) {
        if chunk.len() >= BUFFER_BYTES {
            self.cut = self.cut || !self.kept.is_empty() || chunk.len() > BUFFER_BYTES;
            self.kept.clear();
            self.kept
                .extend_from_slice(&chunk[chunk.len() - BUFFER_BYTES..]);
            return;
        }
        self.kept.extend_from_slice(chunk);
        if self.kept.len() > BUFFER_BYTES {
            let over = self.kept.len() - BUFFER_BYTES;
            self.kept.drain(..over);
            self.cut = true;
        }
    }

    /// The cleaned tail of what was pushed.
    #[must_use]
    pub fn finish(&self) -> RunOutput {
        RunOutput::build(&self.kept, self.cut)
    }
}

/// Pattern: Value Object - the cleaned last lines of one run. People only: it can be shown and nothing else.
#[derive(Clone, Debug, Default)]
pub struct RunOutput {
    text: String,
}

impl RunOutput {
    /// Nothing was said.
    #[must_use]
    pub fn empty() -> Self {
        Self::default()
    }

    /// The cleaned tail of `raw`: lossy UTF-8, controls and escape sequences gone, bidi marks gone, the secret part of web addresses
    /// gone (`user:pass@`), then the last [`MAX_LINES`] lines and [`MAX_BYTES`] bytes.
    ///
    /// `raw` must be the WHOLE output; a stream is read through a [`TailBuffer`], which knows when it dropped the head. Redaction
    /// covers the userinfo of web addresses only: a token in a query string (`?token=`) is NOT removed.
    #[must_use]
    pub fn from_tail(raw: &[u8]) -> Self {
        Self::build(raw, false)
    }

    /// `head_dropped`: bytes before `raw` were thrown away, so its first line may be partial (a cut inside `https://u:secret@h` would
    /// leave `secret@h` that no rule can tell from text): that first line is never shown. The same holds for a cut by the byte bound.
    fn build(raw: &[u8], head_dropped: bool) -> Self {
        let raw = if head_dropped {
            match raw.iter().position(|byte| *byte == b'\n') {
                Some(end) => &raw[end + 1..],
                None => &[],
            }
        } else {
            raw
        };
        let cleaned = redact_userinfo(&strip(&String::from_utf8_lossy(raw)));
        let lines: Vec<&str> = cleaned.lines().collect();
        let from = lines.len().saturating_sub(MAX_LINES);
        let mut text = lines[from..].join("\n");
        if text.len() > MAX_BYTES {
            let mut cut = text.len() - MAX_BYTES;
            while !text.is_char_boundary(cut) {
                cut += 1;
            }
            text = match text[cut..].split_once('\n') {
                Some((_, rest)) => rest.to_string(),
                None => String::new(),
            };
        }
        Self { text }
    }

    /// Whether nothing was said.
    #[must_use]
    pub fn is_silent(&self) -> bool {
        self.text.is_empty()
    }
}

impl fmt::Display for RunOutput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

fn is_hidden_mark(c: char) -> bool {
    matches!(
        c,
        '\u{202A}'..='\u{202E}'
            | '\u{2066}'..='\u{2069}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{200E}'
            | '\u{200F}'
            | '\u{061C}'
            | '\u{200B}'..='\u{200D}'
            | '\u{FEFF}'
    )
}

/// Takes out escape sequences, controls (a tab becomes a space, a line end stays) and hidden direction marks.
fn strip(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' => match chars.next() {
                Some('[') => {
                    for end in chars.by_ref() {
                        if ('\u{40}'..='\u{7e}').contains(&end) {
                            break;
                        }
                    }
                }
                Some(']' | 'P' | '_' | '^' | 'X') => {
                    while let Some(end) = chars.next() {
                        if end == '\u{7}' || (end == '\u{1b}' && chars.next_if_eq(&'\\').is_some())
                        {
                            break;
                        }
                    }
                }
                _ => {}
            },
            '\n' => out.push('\n'),
            '\t' => out.push(' '),
            c if c.is_control() || is_hidden_mark(c) => {}
            c => out.push(c),
        }
    }
    out
}

/// Takes `user:pass@` out of every `scheme://user:pass@host` (a repository address can carry a secret).
fn redact_userinfo(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("://") {
        let (head, tail) = rest.split_at(at + 3);
        out.push_str(head);
        let end = tail
            .find(|c: char| c.is_whitespace() || c == '/')
            .unwrap_or(tail.len());
        match tail[..end].rfind('@') {
            Some(i) => out.push_str(&tail[i + 1..end]),
            None => out.push_str(&tail[..end]),
        }
        rest = &tail[end..];
    }
    out.push_str(rest);
    out
}

/// Pattern: Value Object - how one elevated run ended and what it said.
#[derive(Clone, Debug)]
pub struct Finished {
    ended: crate::Ended,
    exit_code: Option<i32>,
    output: RunOutput,
}

impl Finished {
    /// A run that ended with `ended`, its `exit_code` (if the system gave one) and its cleaned `output`.
    #[must_use]
    pub fn new(ended: crate::Ended, exit_code: Option<i32>, output: RunOutput) -> Self {
        Self {
            ended,
            exit_code,
            output,
        }
    }

    /// A run that ended with `ended` and said nothing that was kept.
    #[must_use]
    pub fn silent(ended: crate::Ended) -> Self {
        Self::new(ended, None, RunOutput::empty())
    }

    /// How it ended.
    #[must_use]
    pub fn ended(&self) -> crate::Ended {
        self.ended
    }

    /// The exit code, a typed value of its own (never part of the text).
    #[must_use]
    pub fn exit_code(&self) -> Option<i32> {
        self.exit_code
    }

    /// What it said, for people.
    #[must_use]
    pub fn output(&self) -> &RunOutput {
        &self.output
    }
}
