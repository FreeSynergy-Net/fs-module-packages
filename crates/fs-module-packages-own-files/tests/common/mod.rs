#![allow(dead_code)]
//! Test bench of the own-files kind: the kind behind the rules of `Native`, driven with orders (the command door is the module's,
//! with its own tests). The small local fakes of this file replace the kit of the frozen OS crate: a signer that vouches for every
//! byte, and a privilege that is never allowed to run (own-files must never ask the person).
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use fs_kernel_registry::Keyed;
use fs_kernel_signing::{
    Digest, Fingerprint, Purpose, Staged, Verified, Verifier, VerifyError, VerifyRequest,
};
use fs_kernel_types::contract_name::CheckedName as _;
use fs_module_packages_own_files::{OwnFiles, RunningCheck};
use fs_module_packages_system::{
    ElevatedRun, Finished, Native, Order, OsRefusal, PackageName, Presence, Privilege, Version,
};

struct Signer;
impl Keyed for Signer {
    fn key(&self) -> &'static str {
        "conformance"
    }
}
impl Verifier for Signer {
    fn verify(&self, request: &VerifyRequest<'_>) -> Result<Verified, VerifyError> {
        Verified::by(
            self,
            request.purpose,
            request.digest.clone(),
            Fingerprint::parse(&"0".repeat(40)).expect("a fingerprint"),
        )
        .ok_or(VerifyError::Missing)
    }
}

/// The host's privilege: it refuses and notes that it was asked. Own-files never uses it.
#[derive(Default)]
pub struct NeverAsked {
    pub asked: AtomicBool,
}
impl Privilege for NeverAsked {
    fn ask(&self, _run: &ElevatedRun) -> Result<Finished, OsRefusal> {
        self.asked.store(true, Ordering::SeqCst);
        Err(OsRefusal::forbidden(
            "the test never allows an elevated run",
        ))
    }
}

/// The proof of the fake signer for `bytes`.
pub fn proof(bytes: &[u8]) -> Verified {
    let purpose = Purpose::parse("package").expect("a purpose");
    let digest = Digest::of(bytes);
    Signer
        .verify(&VerifyRequest::new(Path::new("test"), &digest, &purpose))
        .expect("the test signer vouches")
}

/// A stage entry for exactly these bytes.
pub fn staged(bytes: &[u8]) -> Staged {
    Staged::new(proof(bytes), bytes.to_vec()).expect("the hash of these bytes")
}

pub fn name(text: &str) -> PackageName {
    PackageName::new(text).expect("a name")
}

pub struct Idle;
impl RunningCheck for Idle {
    fn is_running(&self, _: &str) -> bool {
        false
    }
}

pub fn system(root: &Path) -> Native<OwnFiles> {
    Native::new(OwnFiles::new(root, Box::new(Idle)).expect("the name of the system"))
}

/// Installs or updates `n` at `v` from `bytes` the way the module does: one order, the rules of `Native`. The error is the detail
/// of the refusal.
pub fn put(root: &Path, n: &str, v: Version, bytes: &[u8]) -> Result<(), String> {
    let object = system(root);
    let stage = staged(bytes);
    let n = name(n);
    let privilege = NeverAsked::default();
    let done = object
        .place(&Order::new(&n, v, &stage, "test"), &privilege)
        .map_err(|r| r.detail().to_owned());
    assert!(!privilege.asked.load(Ordering::SeqCst), "never asks");
    done
}

/// The way back the person chooses: to a kept version (`Some`), or taking a fresh install away (`None`).
pub fn restore(root: &Path, n: &str, previous: Option<Version>) -> Result<(), String> {
    let object = system(root);
    let Some(package) = PackageName::new(n) else {
        return Err("bad-name".into());
    };
    let privilege = NeverAsked::default();
    let done = match previous {
        Some(v) => object.downgrade(&package, &v, &privilege),
        None => object.go_back(&package, &Presence::Absent, &privilege),
    };
    done.map_err(|r| r.detail().to_owned())
}

/// A gzip tar of the named entries (file names with their text), every file `755`.
pub fn tar_of(files: &[(&str, &str)]) -> Vec<u8> {
    let mut raw = Vec::new();
    let enc = flate2::write::GzEncoder::new(&mut raw, flate2::Compression::fast());
    let mut b = tar::Builder::new(enc);
    for (path, content) in files {
        let mut h = tar::Header::new_gnu();
        h.set_size(content.len() as u64);
        h.set_mode(0o755);
        h.set_cksum();
        b.append_data(&mut h, path, content.as_bytes()).unwrap();
    }
    b.into_inner().unwrap().finish().unwrap();
    raw
}

/// The archive of the old bench: one program `bin/prog` with `content`.
pub fn bytes(_dir: &Path, _file: &str, content: &str) -> Vec<u8> {
    tar_of(&[("bin/prog", content)])
}
