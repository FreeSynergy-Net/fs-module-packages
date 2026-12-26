//! Pattern: Facade – the start of the service: the arguments, the module folder, the dev handover, the door client, the listen.

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

/// Runs the service with the arguments after the program name: exactly `--socket <path>`. Returns only on a refusal.
pub fn run(arguments: impl Iterator<Item = OsString>) -> ExitCode {
    let arguments: Vec<OsString> = arguments.collect();
    let [flag, socket] = arguments.as_slice() else {
        return ExitCode::from(2);
    };
    if flag != "--socket" {
        return ExitCode::from(2);
    }
    let Some(folder) = std::env::current_exe()
        .ok()
        .and_then(|program| program.parent().map(std::path::Path::to_path_buf))
    else {
        return ExitCode::from(3);
    };
    let Ok((handler, door)) = crate::setup::from_folder(&folder) else {
        return ExitCode::from(3);
    };
    let Ok(door) = door.client() else {
        return ExitCode::from(4);
    };
    match crate::listen(&PathBuf::from(socket), handler, door) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::from(5),
    }
}
