//! Rows of the build WITHOUT the feature `dev-fakes`: the real binary refuses to start (a closed exit code, no socket made), and the
//! fakes are not in the source of any file but the gated modules.
//!
//! Pattern: Conformance rows – the default build is the build that ships.

#![cfg(unix)]

use std::path::Path;

#[cfg(not(feature = "dev-fakes"))]
#[test]
fn the_default_build_refuses_to_start_and_makes_no_socket() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let socket = dir.path().join("package.sock");
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_fs-package-core-service"))
        .arg("--socket")
        .arg(&socket)
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(6));
    assert!(!socket.exists());
}

/// Every file that names `AcceptAll`, `DevFeed`, `Handover` or `FixedTrustedKeys` is one of the modules that lib.rs compiles only with the feature.
#[test]
fn the_fakes_are_named_only_in_the_gated_modules() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let gated = [
        "signatures.rs",
        "dev_feed.rs",
        "door.rs",
        "setup.rs",
        "trusted_keys_fixed.rs",
    ];
    for entry in std::fs::read_dir(&src).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap().to_owned();
        let text = std::fs::read_to_string(&path).unwrap();
        let names_fake = ["AcceptAll", "DevFeed", "Handover", "FixedTrustedKeys"]
            .iter()
            .any(|word| {
                text.lines()
                    .any(|l| !l.trim_start().starts_with("//") && l.contains(word))
            });
        if names_fake && name != "lib.rs" {
            assert!(
                gated.contains(&name.as_str()),
                "{name} names a fake but is not gated"
            );
        }
    }
    let lib = std::fs::read_to_string(src.join("lib.rs")).unwrap();
    for module in [
        "dev_feed",
        "door",
        "setup",
        "signatures",
        "trusted_keys_fixed",
    ] {
        let line = format!("pub mod {module};");
        let at = lib.find(&line).unwrap();
        // the two attribute lines above the module: the feature is one of them
        let before: Vec<&str> = lib[..at].lines().rev().take(2).collect();
        assert!(
            before.contains(&"#[cfg(feature = \"dev-fakes\")]"),
            "{module} is not behind the feature"
        );
    }
}
