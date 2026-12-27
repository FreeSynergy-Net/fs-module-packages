//! The program as the process sees it: one refusal for everything that is wrong, and nothing else on its streams.
//!
//! Pattern: Black box on the built binary - run as an ordinary user (the rows skip themselves when the test run is root), so the helper
//! cannot be root and must refuse, whatever the arguments and the environment are; the answer is the same bytes and the same exit code.
#![cfg(all(target_os = "linux", feature = "rpm"))]

use std::process::Command;

const PROGRAM: &str = env!("CARGO_BIN_EXE_fs-install-helper");

fn ask(args: &[&str], pkexec_uid: Option<&str>) -> (i32, String, String) {
    let mut command = Command::new(PROGRAM);
    command.args(args).env_clear();
    if let Some(uid) = pkexec_uid {
        command.env("PKEXEC_UID", uid);
    }
    let done = command.output().expect("the program starts");
    (
        done.status.code().expect("an exit code"),
        String::from_utf8_lossy(&done.stdout).into_owned(),
        String::from_utf8_lossy(&done.stderr).into_owned(),
    )
}

#[test]
fn whatever_is_wrong_the_program_refuses_with_the_same_words_and_the_same_code() {
    if rustix::process::geteuid().is_root() {
        return;
    }
    let id = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
    let cases: [(&[&str], Option<&str>); 6] = [
        (&[], None),
        (&["--help"], None),
        (&[id], None),
        (&[id], Some("1000")),
        (&[id], Some("0")),
        (&[id, "extra"], Some("1000")),
    ];
    for (args, uid) in cases {
        let (code, out, err) = ask(args, uid);
        assert_eq!(code, 1, "{args:?} {uid:?}");
        assert_eq!(out, "", "{args:?} {uid:?}");
        assert_eq!(err, "the install is refused\n", "{args:?} {uid:?}");
    }
}
