//! The package host as a module of the module host: one service on the module socket that serves the word `package.install`
//! (parameter `offer`) and installs an own-files package.
//!
//! Order of an install (fail closed, the first refusal ends it): the door client checks the stamp of the call and hands the handler
//! a `Verified`; the word is read as a typed command; the stamp must still be fit for a write; a job is started (one install of an
//! offer at a time); the offer is read from the source, judged by the five gates of `fs-package` over its `OfferView`, its bytes are
//! measured against the hash of the offer, the signature port vouches, and the staged bytes are placed by the target.
//!
//! FAKES, each named where it lives, and the row of the case runner says so:
//! 1. the door handover (`door`): the module host gives no key to a service yet;
//! 2. the offer source (`dev_feed`): a folder of files, no catalog, the hash measured from the file itself;
//! 3. the signature (`signatures`): every byte is vouched for; two versions of the signing crate are in the graph until `fs-package`
//!    moves to the newer one;
//! 4. the store (`jobs`): in memory, gone with the process;
//! 5. the install target: own-files in a dev folder, no rpm, no root.
//!
//! `module/` is the sample of the module folder (`module.toml`, `commands.toml` with the word) the module host finds next to the
//! program file `service`.
//!
//! Written with AI help (Claude Sonnet 5.5).
//!
//! Pattern: Facade – [`run`] puts the parts of the dev start together; every part is a port or a small object behind it.
#![deny(missing_docs)]
#![warn(clippy::pedantic)]

pub mod answer;
pub mod dev_feed;
pub mod door;
pub mod handler;
pub mod installer;
pub mod jobs;
#[cfg(unix)]
mod listen;
pub mod own_files;
pub mod ports;
pub mod setup;
pub mod signatures;
pub mod word;

#[cfg(unix)]
pub use listen::listen;
#[cfg(unix)]
pub use run::run;

#[cfg(unix)]
mod run {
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
}
