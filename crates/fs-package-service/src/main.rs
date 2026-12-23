//! The program `fs-package-service`. All of it is in the library and in the shell of every module service.
//!
//! Pattern: Facade - one call, with the owner source of the module person. The service stays up while it waits for its owner.

use std::process::ExitCode;

use fs_kernel_service_shell::{Words, serve_late};
use fs_package_service::PackagesModule;
use fs_kernel_service_shell::installation_source;

fn main() -> ExitCode {
    let running = std::env::current_exe().unwrap_or_default();
    serve_late(
        PackagesModule,
        Words::from_env(),
        installation_source(&running),
        std::io::stderr(),
    )
}
