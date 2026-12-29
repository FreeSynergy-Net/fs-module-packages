//! A pretended system behind the commander of `fs-lib-system-program` (queries) and a pretended privilege (the one elevated command).
//!
//! Pattern: Test Double - no test starts a program. The bytes of a pretended package are `name|version`. The privilege, the spy on the
//! elevated runs, the stage entry and the scratch folder are the kit of fs-core-os (rustc cfg `fs_os_fake`); only the pretended `rpm` and `dnf` are the
//! kind's own. Written with AI help (Claude Sonnet 5.5).
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use fs_core_os::kit::{Agreeing, Bench as Folder, Ran, bench_folder, staged};
use fs_core_os::{Answer, Fingerprint, Native, Order, Privilege, RepoId, TrustedTool};
use fs_core_value::{CheckedName as _, PackageName, Version};
use fs_lib_system_program::Ended;
use fs_lib_system_program::fake::{Call, Fake};

use crate::Rpm;
use crate::tests_origin::{Says, answer as origin_answer};

/// The pin of the tests (a made-up fingerprint) and the line the rpm db lists for it.
pub(crate) const PIN: &str = "16a4a3ee563aef51fcf0c55ded7b57c4a1904342";

pub(crate) struct System {
    /// What is installed, by name.
    pub(crate) installed: BTreeMap<String, String>,
    /// Replaces the answer of every query of the system: exit code and output.
    pub(crate) query: Option<(i32, String)>,
    /// Replaces the answer about a file.
    pub(crate) file: Option<(i32, String)>,
    /// Replaces the answer to `rpm -qp --requires`.
    pub(crate) requires: Option<(i32, String)>,
    /// Capabilities some installed package provides.
    pub(crate) provides: Vec<String>,
    /// The answer to `rpm -qp --provides`, and to the versions of an installed capability.
    pub(crate) says: (String, String),
    /// The answer to `rpm -ql`: exit code and the files of the package, one per line.
    pub(crate) listing: (i32, String),
    /// The answer to `rpmkeys --list`: the keys the rpm db trusts, one per line (fingerprint, then the name).
    pub(crate) keys: String,
    /// Replaces the answer to `dnf repolist --all`: exit code and output.
    pub(crate) repolist: Option<(i32, String)>,
    /// The answers about where a package came from.
    pub(crate) origin: Says,
    /// The elevated run fails (anything but 0) and changes nothing.
    pub(crate) root: i32,
    /// The elevated run times out and changes nothing.
    pub(crate) timeout: bool,
}

impl Default for System {
    fn default() -> Self {
        Self {
            installed: BTreeMap::new(),
            query: None,
            file: None,
            requires: None,
            provides: Vec::new(),
            says: (String::new(), String::new()),
            listing: (0, String::new()),
            keys: format!("{PIN} FreeSynergy Release <support@freesynergy.net> public key\n"),
            repolist: None,
            origin: Says::default(),
            root: 0,
            timeout: false,
        }
    }
}

fn ended(code: i32, out: &str) -> Ended {
    Ended::new(Some(code), out, "boom")
}

fn answer(system: &System, program: &str, args: &[&str]) -> Ended {
    let last = args.last().copied().unwrap_or_default();
    if program == "/usr/bin/rpmkeys" && args == ["--list"] {
        return ended(0, &system.keys);
    }
    if args == ["repolist", "--all"] {
        let (code, out) = system.repolist.clone().unwrap_or((0, String::new()));
        return ended(code, &out);
    }
    if args.first() == Some(&"-ql") {
        return ended(system.listing.0, &system.listing.1);
    }
    if let Some(ended) = origin_answer(&system.origin, program, args) {
        return ended;
    }
    if args.contains(&"--provides") {
        return ended(0, &system.says.0);
    }
    if args.contains(&"--whatprovides") && args.contains(&"--qf") {
        return ended(0, &system.says.1);
    }
    if args.contains(&"--whatprovides") {
        if system.provides.iter().any(|p| p == last) {
            return ended(0, "tasks-1.0.0-1.fc45.x86_64\n");
        }
        return Ended::new(Some(1), &format!("no package provides {last}\n"), "");
    }
    if args.contains(&"--requires") {
        let (code, out) = system.requires.clone().unwrap_or((0, String::new()));
        return ended(code, &out);
    }
    if args[0] == "-qp" {
        let held = || fs::read_to_string(last).unwrap_or_default();
        return system.file.clone().map_or_else(
            || ended(0, &format!("{}\n", held())),
            |(code, out)| ended(code, &out),
        );
    }
    if let Some((code, out)) = &system.query {
        return ended(*code, out);
    }
    match system.installed.get(last) {
        Some(version) => ended(0, &format!("{last}|{version}\n")),
        None => Ended::new(Some(1), &format!("package {last} is not installed\n"), ""),
    }
}

/// What the pretended `dnf` does to the pretended system when it works: install the files it is handed, or remove the last name.
fn change(system: &Mutex<System>, args: &[String]) {
    let mut system = system.lock().unwrap();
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
}

/// The judge of the tests: every candidate is a made-up tool of the kit (no judgement), so the first one, `dnf5`, is the tool.
pub(crate) fn made_up(path: &std::path::Path) -> Answer<TrustedTool> {
    Ok(TrustedTool::made_up_for_kit(path))
}

pub(crate) struct Bench {
    folder: Folder,
    pub(crate) files: PathBuf,
    pub(crate) object: Native<Rpm>,
    host: Agreeing,
    system: Arc<Mutex<System>>,
    fake: Fake,
}

impl Bench {
    /// A bench below the folder of the test binary (inside the build's target folder, never below /tmp); the path is its own real path.
    pub(crate) fn new() -> Self {
        Self::new_off(Vec::new())
    }

    /// A bench whose kind switches off `off` for installs.
    pub(crate) fn new_off(off: Vec<RepoId>) -> Self {
        let folder = bench_folder("fs-rpm-");
        let files = folder.files.clone();
        let system = Arc::new(Mutex::new(System::default()));
        let seen = Arc::clone(&system);
        let fake = Fake::new(move |program, args| Ok(answer(&seen.lock().unwrap(), program, args)));
        let pin = Fingerprint::parse(PIN).expect("a fingerprint");
        let rpm =
            Rpm::with_commander(&files, pin, made_up, Box::new(fake.clone())).switching_off(off);
        let changed = Arc::clone(&system);
        let host = Agreeing::new(move |args| change(&changed, args));
        Self {
            folder,
            files,
            object: Native::new(rpm),
            host,
            system,
            fake,
        }
    }

    pub(crate) fn privilege(&self) -> &dyn Privilege {
        &self.host
    }

    /// Changes the pretended system; a run of root that is set to fail or to time out changes nothing.
    pub(crate) fn set(&self, change: impl FnOnce(&mut System)) {
        let mut system = self.system.lock().unwrap();
        change(&mut system);
        if system.timeout {
            self.host.time_out();
        } else if system.root != 0 {
            self.host.fail();
        }
    }

    pub(crate) fn calls(&self) -> Vec<Call> {
        self.fake.calls()
    }

    /// What was run with root rights.
    pub(crate) fn as_root(&self) -> Vec<Ran> {
        self.host.ran()
    }

    /// Nothing of ours is left in the folder.
    pub(crate) fn clean(&self) -> bool {
        self.folder.clean()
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
    PackageName::parse("tasks").unwrap()
}
