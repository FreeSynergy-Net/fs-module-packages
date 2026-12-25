//! A pretended system behind the commander of `fs-lib-system-program` (queries) and a pretended privilege (the one elevated command).
//!
//! Pattern: Test Double - no test starts a program. The bytes of a pretended package are `name|version`. The old kind used the fakes
//! of `fs-kernel-os` (kit); the system crate has none, so this is the smallest local one. Written with AI help (Claude Sonnet 5.5).
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use fs_lib_system_program::Ended;
use fs_lib_system_program::fake::{Call, Fake};
use fs_module_packages_system::{
    Argument, ElevatedRun, Ended as Elevated, Finished, Native, Order, OsRefusal, PackageName,
    Privilege, ProgramOrigin, TrustedProgram, Version,
};

use crate::Deb;
use crate::test_stage::staged;

#[derive(Default)]
pub(crate) struct System {
    /// What is installed, by name.
    pub(crate) installed: BTreeMap<String, String>,
    /// Replaces the answer of every query of the system: exit code and output.
    pub(crate) query: Option<(i32, String)>,
    /// Replaces the answer about a file.
    pub(crate) file: Option<(i32, String)>,
    /// The elevated run fails (anything but 0) and changes nothing.
    pub(crate) root: i32,
    /// The elevated run times out and changes nothing.
    pub(crate) timeout: bool,
}

fn ended(code: i32, out: &str) -> Ended {
    Ended::new(Some(code), out, "boom")
}

/// What `source:Upstream-Version` says of a full version.
fn upstream(full: &str) -> &str {
    let rest = full.split_once(':').map_or(full, |(_, rest)| rest);
    rest.rsplit_once('-').map_or(rest, |(upstream, _)| upstream)
}

fn answer(system: &System, program: &str, args: &[&str]) -> Ended {
    let last = args.last().copied().unwrap_or_default();
    if program == "/usr/bin/dpkg-deb" {
        if let Some((code, out)) = &system.file {
            return ended(*code, out);
        }
        let held = fs::read_to_string(args[1]).unwrap_or_default();
        let (name, version) = held.split_once('|').unwrap_or_default();
        return ended(0, &format!("Package: {name}\nVersion: {version}\n"));
    }
    if let Some((code, out)) = &system.query {
        return ended(*code, out);
    }
    match system.installed.get(last) {
        Some(version) => ended(0, &format!("ii |{}\n", upstream(version))),
        None => ended(1, ""),
    }
}

/// What one elevated run was: the tool, its arguments (as received and as typed) and what the file it was handed held then.
#[derive(Clone, Debug)]
pub(crate) struct Ran {
    pub(crate) program: String,
    pub(crate) args: Vec<String>,
    pub(crate) typed: Vec<Argument>,
    pub(crate) file: Option<Vec<u8>>,
}

/// The privilege of the host: the person agrees, the pretended tool changes the pretended system.
struct Agrees {
    system: Arc<Mutex<System>>,
    ran: Arc<Mutex<Vec<Ran>>>,
}

impl Privilege for Agrees {
    fn ask(&self, run: &ElevatedRun) -> Result<Finished, OsRefusal> {
        let args: Vec<String> = run
            .arguments()
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        let file = args
            .iter()
            .find(|a| a.starts_with('/'))
            .and_then(|path| fs::read(path).ok());
        self.ran.lock().unwrap().push(Ran {
            program: run.program().path().to_string_lossy().into_owned(),
            args: args.clone(),
            typed: run.typed_arguments().to_vec(),
            file,
        });
        let mut system = self.system.lock().unwrap();
        if system.timeout {
            return Ok(Finished::silent(Elevated::TimedOut));
        }
        if system.root != 0 {
            return Ok(Finished::silent(Elevated::Failed));
        }
        if args.first().map(String::as_str) == Some("install") {
            for file in args.iter().filter(|a| a.starts_with('/')) {
                let held = fs::read_to_string(file).unwrap_or_default();
                if let Some((name, version)) = held.split_once('|') {
                    system.installed.insert(name.into(), version.into());
                }
            }
        } else {
            system
                .installed
                .remove(args.last().map_or("", String::as_str));
        }
        Ok(Finished::silent(Elevated::Succeeded))
    }
}

pub(crate) struct Bench {
    _tmp: tempfile::TempDir,
    pub(crate) files: PathBuf,
    pub(crate) object: Native<Deb>,
    host: Agrees,
    system: Arc<Mutex<System>>,
    ran: Arc<Mutex<Vec<Ran>>>,
    fake: Fake,
}

impl Bench {
    /// A bench below the folder of the test binary (inside the build's target folder, never below /tmp); the path is its own real path.
    pub(crate) fn new() -> Self {
        let exe = std::env::current_exe().expect("the test binary");
        let tmp = tempfile::Builder::new()
            .prefix("fs-deb-")
            .tempdir_in(exe.parent().expect("a folder"))
            .expect("a fresh folder");
        let files = fs::canonicalize(tmp.path())
            .expect("real path")
            .join("files");
        let system = Arc::new(Mutex::new(System::default()));
        let ran = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&system);
        let fake = Fake::new(move |program, args| Ok(answer(&seen.lock().unwrap(), program, args)));
        let mut deb = Deb::with_commander(&files, Box::new(fake.clone()));
        deb.made_up_tool = Some(TrustedProgram::made_up_for_kit(
            "/usr/bin/apt-get".into(),
            ProgramOrigin::SystemTool,
        ));
        let host = Agrees {
            system: Arc::clone(&system),
            ran: Arc::clone(&ran),
        };
        Self {
            _tmp: tmp,
            files,
            object: Native::new(deb),
            host,
            system,
            ran,
            fake,
        }
    }

    pub(crate) fn privilege(&self) -> &dyn Privilege {
        &self.host
    }

    pub(crate) fn set(&self, change: impl FnOnce(&mut System)) {
        change(&mut self.system.lock().unwrap());
    }

    pub(crate) fn calls(&self) -> Vec<Call> {
        self.fake.calls()
    }

    /// What was run with root rights.
    pub(crate) fn as_root(&self) -> Vec<Ran> {
        self.ran.lock().unwrap().clone()
    }

    /// Nothing of ours is left in the folder.
    pub(crate) fn clean(&self) -> bool {
        fs::read_dir(&self.files).map_or(true, |d| d.count() == 0)
    }

    /// `tasks` 1.0.0 with a file that holds `file`; the error is the detail of the refusal.
    pub(crate) fn place(&self, file: &str) -> Result<(), String> {
        let bytes = staged(file.as_bytes());
        let tasks = name();
        self.object
            .place(
                &Order::new(&tasks, Version::new(1, 0, 0), &bytes, ""),
                self.privilege(),
            )
            .map_err(|r| r.detail().to_owned())
    }
}

pub(crate) fn name() -> PackageName {
    PackageName::new("tasks").unwrap()
}
