//! The program file of the service: `--socket <path>` from the module host, everything else from the dev start. Logic is in the library.
//!
//! Pattern: Humble Object – no decision here, only the hand-over to `fs_package_core_service::run`.

#[cfg(unix)]
fn main() -> std::process::ExitCode {
    fs_package_core_service::run(std::env::args_os().skip(1))
}

#[cfg(not(unix))]
fn main() -> std::process::ExitCode {
    std::process::ExitCode::FAILURE
}
