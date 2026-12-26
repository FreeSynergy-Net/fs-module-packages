//! Pattern: Facade – the start of the service: the arguments, the module folder, the dev handover, the door client, the listen.
//! Without the feature `dev-fakes` there is no signature port and the start is refused (see the crate docs).

use std::ffi::OsString;
use std::process::ExitCode;

/// The exit code of a start that is refused because the build has no signature port.
#[cfg(not(feature = "dev-fakes"))]
const NO_SIGNATURE_PORT: u8 = 6;

/// Runs the service with the arguments after the program name: exactly `--socket <path>`. Returns only on a refusal.
pub fn run(arguments: impl Iterator<Item = OsString>) -> ExitCode {
    let arguments: Vec<OsString> = arguments.collect();
    let [flag, socket] = arguments.as_slice() else {
        return ExitCode::from(2);
    };
    if flag != "--socket" {
        return ExitCode::from(2);
    }
    start(std::path::Path::new(socket))
}

#[cfg(not(feature = "dev-fakes"))]
fn start(_socket: &std::path::Path) -> ExitCode {
    eprintln!("fs-package-core-service: no signature port in this build; refusing to start");
    ExitCode::from(NO_SIGNATURE_PORT)
}

#[cfg(feature = "dev-fakes")]
fn start(socket: &std::path::Path) -> ExitCode {
    let Some(folder) = std::env::current_exe()
        .ok()
        .and_then(|program| program.parent().map(std::path::Path::to_path_buf))
    else {
        return ExitCode::from(3);
    };
    // the dev root is the folder that holds the install folder that holds the module folder
    let Some(root) = folder.parent().and_then(std::path::Path::parent) else {
        return ExitCode::from(3);
    };
    let Ok((handler, door)) = crate::setup::from_folder(&folder, root) else {
        return ExitCode::from(3);
    };
    let Ok(door) = door.client() else {
        return ExitCode::from(4);
    };
    match crate::listen(socket, handler, door) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::from(5),
    }
}
