//! The program the prompt runs: `fs-install-helper <plan-id>`.
//!
//! Pattern: Humble object - everything is in the library; this only hands over the arguments and the one environment word `pkexec`
//! sets, and turns the outcome into the exit code and one line.

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let uid = std::env::var("PKEXEC_UID").ok();
    let outcome = fs_module_packages_helper::run_process(&args, uid.as_deref());
    if !outcome.words().is_empty() {
        eprintln!("{}", outcome.words());
    }
    ExitCode::from(outcome.exit_code())
}
