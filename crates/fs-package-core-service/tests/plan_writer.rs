//! Rows of the plan writer: the canonical text, the id of its bytes, create-new files with private modes, refused values, and a
//! signer that says no (or not yet) leaving nothing on disk.
//!
//! Pattern: Conformance rows – each row names the one thing it proves.

#![cfg(unix)]

// the offer source of the rows only; the door rig of `support/mod.rs` is not needed here
#[path = "support/source.rs"]
mod source;

use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::sync::{Arc, Mutex};

use fs_core_os::{InstallPlan, PlanId};
use fs_package::view::Target as MachineTarget;
use fs_package::{Gates, Kinds, Machine, ReleaseKeys};
use fs_package_core_service::installer::Installer;
use fs_package_core_service::own_files::OwnFilesTarget;
use fs_package_core_service::plan_context_fake::FixedContext;
use fs_package_core_service::plan_place::PlanPlace;
use fs_package_core_service::plan_signer::{PlanAnswer, PlanSigner, SignRefused};
use fs_package_core_service::plan_signer_fake::{ApproveAtOnce, FAKE_SIGNATURE};
use fs_package_core_service::plan_writer::{PlanRequest, PlanWriter};
use fs_package_core_service::ports::{Signatures, SystemClock};
use fs_package_core_service::signatures::accept_all;
use source::{Fixed, offer_of, tar_of};

fn installer(source: Fixed, tree: &Path) -> Installer {
    let checks = accept_all();
    let gates = Gates::standard(Kinds::new(["program"], ["server"]), checks.clone()).unwrap();
    let machine = Machine::new(vec![
        MachineTarget::parse("linux-gnu+x86_64+tar-gz").unwrap(),
    ]);
    Installer::new(
        gates,
        machine,
        Box::new(source),
        Signatures {
            checks,
            keys: ReleaseKeys::default(),
            clock: Box::new(SystemClock),
        },
        Box::new(OwnFilesTarget::below(tree).unwrap()),
    )
}

const DIGEST: &str = "abababababababababababababababababababababababababababababababab";
const STAGED: &str = "tasks-1.2.3.rpm";

/// The canonical bytes of the plan the writer must make for `staged` (the fixed context, one install step, 9 staged bytes).
fn text(staged: &str) -> Vec<u8> {
    use fs_core_os::{PlanStep, PlanSystem, StagedName};
    use fs_core_value::{CheckedName as _, Digest, PackageName, Version};
    use fs_package_core_service::plan_writer::PlanContext as _;
    let context = FixedContext;
    InstallPlan::new(
        context.nonce(),
        context.user(),
        context.boot(),
        context.expires(),
        vec![PlanStep::Install {
            system: PlanSystem::Rpm,
            name: PackageName::parse("tasks").unwrap(),
            version: Version::parse("1.2.3").unwrap(),
            digest: Digest::parse(DIGEST).unwrap(),
            size: 9,
            staged: StagedName::parse(staged).unwrap(),
        }],
    )
    .unwrap()
    .to_bytes()
}

fn runtime() -> tempfile::TempDir {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    dir
}

fn request<'a>(staged_name: &'a str, package: &'a str) -> PlanRequest<'a> {
    PlanRequest {
        package,
        version: "1.2.3",
        digest_hex: DIGEST,
        staged_name,
        staged: b"rpm bytes",
    }
}

fn writer(runtime: &Path, signer: Box<dyn PlanSigner>) -> PlanWriter {
    PlanWriter::new(
        signer,
        Box::new(PlanPlace::below(runtime).unwrap()),
        Box::new(FixedContext),
    )
}

fn plans(runtime: &Path) -> std::path::PathBuf {
    runtime.join("freesynergy/install-plans")
}

fn names(folder: &Path) -> Vec<String> {
    let mut all: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    all.sort();
    all
}

/// A signer that remembers the bytes it was asked about and answers as told.
struct Told(Arc<Mutex<Vec<Vec<u8>>>>, Result<PlanAnswer, SignRefused>);

impl PlanSigner for Told {
    fn sign(&self, plan: &[u8]) -> Result<PlanAnswer, SignRefused> {
        self.0.lock().unwrap().push(plan.to_vec());
        self.1.clone()
    }
}

#[test]
fn the_plan_file_is_the_canonical_text_and_its_name_is_the_id_of_its_bytes() {
    let dir = runtime();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let signer = Told(asked.clone(), Ok(PlanAnswer::Signed(b"sig".to_vec())));
    let id = writer(dir.path(), Box::new(signer))
        .write(&request(STAGED, "tasks"))
        .unwrap();
    let folder = plans(dir.path());
    let bytes = std::fs::read(folder.join(format!("{}.toml", id.to_hex()))).unwrap();
    assert_eq!(bytes, text(STAGED));
    assert_eq!(id, PlanId::of_plan(&bytes));
    // the person is asked about exactly the bytes that were written, the signature is stored as given
    assert_eq!(asked.lock().unwrap().as_slice(), [bytes]);
    assert_eq!(
        std::fs::read(folder.join(format!("{}.sig", id.to_hex()))).unwrap(),
        b"sig"
    );
    assert_eq!(std::fs::read(folder.join(STAGED)).unwrap(), b"rpm bytes");
}

#[test]
fn files_are_private_and_the_folder_too() {
    let dir = runtime();
    let id = writer(dir.path(), Box::new(ApproveAtOnce))
        .write(&request(STAGED, "tasks"))
        .unwrap();
    let folder = plans(dir.path());
    let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&folder), 0o700);
    for name in [
        format!("{}.toml", id.to_hex()),
        format!("{}.sig", id.to_hex()),
        STAGED.to_owned(),
    ] {
        assert_eq!(mode(&folder.join(name)), 0o600);
    }
    assert_eq!(
        std::fs::read(folder.join(format!("{}.sig", id.to_hex()))).unwrap(),
        FAKE_SIGNATURE
    );
}

#[test]
fn a_second_write_of_the_same_plan_is_refused_and_changes_nothing() {
    let dir = runtime();
    let w = writer(dir.path(), Box::new(ApproveAtOnce));
    w.write(&request(STAGED, "tasks")).unwrap();
    let folder = plans(dir.path());
    let before = names(&folder);
    let no = w.write(&request(STAGED, "tasks")).unwrap_err();
    assert_eq!(
        (no.code, no.detail.as_deref()),
        ("plan-not-written", Some("files: file-exists"))
    );
    assert_eq!(names(&folder), before);
    assert_eq!(std::fs::read(folder.join(STAGED)).unwrap(), b"rpm bytes");
}

#[test]
fn a_collision_on_the_last_file_removes_what_this_call_made() {
    let dir = runtime();
    let w = writer(dir.path(), Box::new(ApproveAtOnce));
    // the plan file of this install already exists (the plan is the last file made), so the staged file and the signature this call made go
    let id = PlanId::of_plan(&text("b.rpm"));
    let folder = plans(dir.path());
    let blocker = format!("{}.toml", id.to_hex());
    std::fs::write(folder.join(&blocker), b"mine").unwrap();
    let no = w.write(&request("b.rpm", "tasks")).unwrap_err();
    assert_eq!(no.detail.as_deref(), Some("files: file-exists"));
    assert_eq!(names(&folder), std::slice::from_ref(&blocker));
    assert_eq!(std::fs::read(folder.join(blocker)).unwrap(), b"mine");
}

#[test]
fn values_the_draft_does_not_take_are_refused_with_one_answer_and_write_nothing() {
    let dir = runtime();
    let w = writer(dir.path(), Box::new(ApproveAtOnce));
    let long = format!("{}.rpm", "a".repeat(129));
    for (staged, package) in [
        ("../x.rpm", "tasks"),
        (".hidden", "tasks"),
        ("-flag", "tasks"),
        ("Up.rpm", "tasks"),
        (long.as_str(), "tasks"),
        ("", "tasks"),
        (STAGED, "Not A Name"),
    ] {
        let no = w.write(&request(staged, package)).unwrap_err();
        assert_eq!(
            (no.code, no.detail),
            ("plan-refused", None),
            "{staged:?} {package:?}"
        );
    }
    let bad = PlanRequest {
        digest_hex: "ABAB",
        ..request(STAGED, "tasks")
    };
    assert_eq!(w.write(&bad).unwrap_err().code, "plan-refused");
    let bad = PlanRequest {
        version: "not a version",
        ..request(STAGED, "tasks")
    };
    assert_eq!(w.write(&bad).unwrap_err().code, "plan-refused");
    assert_eq!(names(&plans(dir.path())), Vec::<String>::new());
}

#[test]
fn no_signature_means_no_file_whatever_the_reason() {
    for (answer, code, detail) in [
        (Ok(PlanAnswer::Declined), "plan-declined", None),
        (Ok(PlanAnswer::Pending), "plan-pending", None),
        (
            Err(SignRefused { code: "door-down" }),
            "plan-not-written",
            Some("signer: door-down".to_owned()),
        ),
    ] {
        let dir = runtime();
        let w = writer(dir.path(), Box::new(Told(Arc::default(), answer)));
        let no = w.write(&request(STAGED, "tasks")).unwrap_err();
        assert_eq!((no.code, no.detail), (code, detail));
        assert_eq!(names(&plans(dir.path())), Vec::<String>::new());
    }
}

#[test]
fn a_runtime_folder_others_can_write_and_a_folder_that_is_not_private_are_refused() {
    let open = runtime();
    std::fs::set_permissions(open.path(), std::fs::Permissions::from_mode(0o777)).unwrap();
    assert_eq!(
        PlanPlace::below(open.path()).unwrap_err().code,
        "folder-untrusted"
    );
    let loose = runtime();
    std::fs::create_dir_all(plans(loose.path())).unwrap();
    std::fs::set_permissions(plans(loose.path()), std::fs::Permissions::from_mode(0o750)).unwrap();
    assert_eq!(
        PlanPlace::below(loose.path()).unwrap_err().code,
        "folder-not-private"
    );
}

#[test]
fn an_install_by_plan_names_the_plan_and_places_nothing() {
    let dir = runtime();
    let tree = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let bytes = tar_of(&[("bin/prog", "one")]);
    let source = Fixed {
        offer: offer_of("clock", None, &bytes, None),
        bytes,
    };
    let installed = installer(source, tree.path())
        .with_plans(writer(dir.path(), Box::new(ApproveAtOnce)))
        .install("clock")
        .unwrap();
    let id = installed.plan.unwrap();
    let folder = plans(dir.path());
    let plan = std::fs::read(folder.join(format!("{}.toml", id.to_hex()))).unwrap();
    assert_eq!(id, PlanId::of_plan(&plan));
    let plan = String::from_utf8(plan).unwrap();
    assert!(plan.contains(&format!("digest = \"{}\"", installed.digest)));
    // the one reader of the core takes exactly what was written
    assert!(InstallPlan::parse(plan.as_bytes()).is_ok());
    assert!(!tree.path().join("current/clock").exists());
}
