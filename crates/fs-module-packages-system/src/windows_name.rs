//! Pattern: Specification - what Windows does to a path part before it looks at it, so the text check of [`Launch`](crate::Launch) must
//! refuse what Windows would read as something else: a trailing dot or space is stripped (`.. ` and `...` act as `..`), a `:` after the
//! drive letter names an alternate data stream, and the reserved device names (`CON`, `NUL`, `COM1` ...) are no file. A pure function
//! over text, so the rule is tested on every platform; only the Windows build asks it.

/// The names Windows reserves for devices, with or without an extension.
const DEVICES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Whether every part of `parts` (the parts of an absolute path, the first one the drive such as `C:`) is a name Windows reads as written.
#[must_use]
pub fn parts_are_plain<'a>(parts: impl IntoIterator<Item = &'a str>) -> bool {
    parts.into_iter().enumerate().all(|(i, part)| {
        let name = if i == 0 && is_drive(part) {
            return true;
        } else {
            part
        };
        !name.ends_with(['.', ' ']) && !name.contains(':') && !is_device(name)
    })
}

fn is_drive(part: &str) -> bool {
    let b = part.as_bytes();
    b.len() == 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
}

fn is_device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end_matches(' ');
    DEVICES.iter().any(|d| d.eq_ignore_ascii_case(stem))
}
