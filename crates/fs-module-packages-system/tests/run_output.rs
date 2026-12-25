//! What an elevated run says: bounded while read, cleaned, redacted, people only.
use std::fmt::Write;

use fs_module_packages_system::{BUFFER_BYTES, MAX_BYTES, MAX_LINES, RunOutput, TailBuffer};

fn shown(raw: &[u8]) -> String {
    RunOutput::from_tail(raw).to_string()
}

#[test]
fn escapes_controls_and_direction_marks_are_gone() {
    let raw = "\u{1b}[31mError\u{1b}[0m: no\u{7}\r\n\u{1b}]0;title\u{7}tab\there \u{202E}evil\u{2066}\u{2028}x";
    assert_eq!(shown(raw.as_bytes()), "Error: no\ntab here evilx");
}

#[test]
fn the_secret_part_of_a_web_address_is_taken_out() {
    let raw = "fetching https://user:pass@repo.example/path and ssh://me@host:22/x";
    assert_eq!(
        shown(raw.as_bytes()),
        "fetching https://repo.example/path and ssh://host:22/x"
    );
}

#[test]
fn only_the_last_lines_are_kept() {
    let mut raw = String::new();
    for n in 0..MAX_LINES + 10 {
        writeln!(raw, "line {n}").expect("a string takes text");
    }
    let text = shown(raw.as_bytes());
    assert_eq!(text.lines().count(), MAX_LINES);
    assert!(text.ends_with(&format!("line {}", MAX_LINES + 9)));
    assert!(text.starts_with("line 10"));
}

#[test]
fn the_bytes_are_bounded_on_a_character_boundary() {
    let raw = "é".repeat(MAX_BYTES);
    let text = shown(raw.as_bytes());
    assert!(text.len() <= MAX_BYTES);
    assert!(text.chars().all(|c| c == 'é'));
}

#[test]
fn the_buffer_holds_its_bound_while_reading() {
    let mut buffer = TailBuffer::new();
    for _ in 0..50 {
        buffer.push(&[b'a'; 1000]);
    }
    buffer.push(b"\nlast words");
    let text = buffer.finish().to_string();
    assert!(text.ends_with("last words"));
    assert!(text.len() <= MAX_BYTES);
    let mut big = TailBuffer::new();
    big.push(&vec![b'b'; BUFFER_BYTES * 3]);
    big.push(b"\nend");
    assert!(big.finish().to_string().ends_with("end"));
}

#[test]
fn a_silent_run_is_silent() {
    assert!(RunOutput::from_tail(b"").is_silent());
    assert!(!RunOutput::from_tail(b"x").is_silent());
}

#[test]
fn a_cut_inside_a_web_address_never_shows_the_secret() {
    let mut buffer = TailBuffer::new();
    buffer.push(&vec![b'x'; BUFFER_BYTES - 12]);
    buffer.push(b"https://u:secret@h.example/path\nlast line");
    let text = buffer.finish().to_string();
    assert!(!text.contains("secret"), "{text}");
    assert!(text.ends_with("last line"));
    let mut one_line = TailBuffer::new();
    one_line.push(&vec![b'y'; BUFFER_BYTES + 5]);
    assert!(one_line.finish().is_silent());
}

#[test]
fn zero_width_characters_and_other_escape_strings_are_gone() {
    let raw = "a\u{200B}b\u{FEFF}c\u{200D}d \u{1b}Pdcs payload\u{1b}\\ \u{1b}_apc\u{7}e";
    assert_eq!(shown(raw.as_bytes()), "abcd  e");
}
