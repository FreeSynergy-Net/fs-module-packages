//! Rows of an install with the REAL `OpenPGP` operator and typed trusted keys: a file signed by the trusted key is installed, a file
//! signed by another key is not, a set that trusts nobody ends the install before the operator is asked; the trust records of the
//! REAL object host (the packages sheet, read with the stamp of the person) reach the operator for an install into the own folder,
//! and never open an install for the machine (by plan).
//!
//! Pattern: Conformance rows – each row names the one thing it proves.

#![cfg(unix)]

mod support;

use std::os::unix::fs::PermissionsExt as _;
use std::sync::Arc;

use fs_door_client::Verified;

use fs_operator_signature_openpgp::OpenPgpSignature;
use fs_operator_signature_openpgp::testkeys::{SignedSecretKey, sign};
use fs_package::OfferView;
use fs_package::SignatureChecks;
use fs_package::view::{Name, Release};
use fs_package_core_service::host_trust_reads::HostTrustReads;
use fs_package_core_service::object_trusted_keys::{KEY_KIND, ObjectTrustedKeys, TRUST_KIND};
use fs_package_core_service::plan_context_fake::FixedContext;
use fs_package_core_service::plan_place::PlanPlace;
use fs_package_core_service::plan_signer_fake::ApproveAtOnce;
use fs_package_core_service::plan_writer::PlanWriter;
use fs_package_core_service::ports::OfferSource;
use fs_package_core_service::record_host::{SHEET, dev_records, open_host, system_millis};
use fs_package_core_service::trusted_keys::{PURPOSE, TrustRefusal, TrustScope, TrustedKeys};
use fs_package_core_service::trusted_keys_fixed::FixedTrustedKeys;
use support::{
    Epoch, a_call, code, detail, exchange, installer_owned, installer_with, keys, offer_of, output,
    tar_of, word,
};

/// The offer `clock`, its bytes and the detached signature of `signer` over them for the purpose of a package.
struct Signed {
    offer: OfferView,
    bytes: Vec<u8>,
    signature: Vec<u8>,
}

impl Signed {
    fn by(signer: &SignedSecretKey) -> Self {
        let bytes = tar_of(&[("bin/prog", "one")]);
        Self {
            offer: offer_of("clock", None, &bytes, None),
            signature: sign(signer, &bytes, &[fs_package::PURPOSE]),
            bytes,
        }
    }
}

impl OfferSource for Signed {
    fn offer(&self, name: &str) -> Option<OfferView> {
        (self.offer.name.as_str() == name).then(|| self.offer.clone())
    }

    fn bytes(&self, _: &Name, _: &Release) -> Option<Vec<u8>> {
        Some(self.bytes.clone())
    }

    fn signature(&self, _: &Name, _: &Release) -> Option<Vec<u8>> {
        Some(self.signature.clone())
    }
}

fn openpgp() -> Arc<SignatureChecks> {
    let mut checks = SignatureChecks::new();
    checks.register(Box::new(OpenPgpSignature)).unwrap();
    Arc::new(checks)
}

/// One install of `clock` from `source` with the real operator and `keys`: the answer and the tree.
fn install(source: Signed, keys: Box<dyn TrustedKeys>) -> (support::Seen, tempfile::TempDir) {
    let tree = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let seen = exchange(
        installer_with(Box::new(source), tree.path(), openpgp(), keys),
        Box::new(dev_records().unwrap()),
        Epoch::Heard,
        true,
        &[word(&[("offer", "clock")])],
    );
    (seen, tree)
}

#[test]
fn a_file_signed_by_the_trusted_key_is_installed() {
    let key = keys::fresh("release");
    let trusted = FixedTrustedKeys(vec![keys::record(&key)]);
    let (seen, tree) = install(Signed::by(&key), Box::new(trusted));
    assert_eq!(
        output(seen.answers[0].as_ref()).as_deref(),
        Some("installed clock 1.0.0")
    );
    assert!(tree.path().join("current/clock/bin/prog").exists());
}

#[test]
fn a_file_signed_by_another_key_is_not_installed() {
    let trusted = FixedTrustedKeys(vec![keys::record(&keys::fresh("release"))]);
    let (seen, tree) = install(Signed::by(&keys::fresh("stranger")), Box::new(trusted));
    assert_eq!(code(seen.answers[0].as_ref()), "not-signed");
    assert_eq!(
        detail(seen.answers[0].as_ref()).as_deref(),
        Some("signature-unknown-key")
    );
    assert!(!tree.path().join("current").exists());
}

#[test]
fn a_set_that_trusts_nobody_ends_the_install_with_its_named_code() {
    let key = keys::fresh("release");
    let mut expired = keys::record(&key);
    expired.valid_until = 1;
    let rows = [
        (FixedTrustedKeys(Vec::new()), "no-trusted-key"),
        (FixedTrustedKeys(vec![expired]), "outside-valid-window"),
    ];
    for (trusted, why) in rows {
        let (seen, tree) = install(Signed::by(&key), Box::new(trusted));
        assert_eq!(code(seen.answers[0].as_ref()), "not-trusted");
        assert_eq!(detail(seen.answers[0].as_ref()).as_deref(), Some(why));
        assert!(!tree.path().join("current").exists());
    }
}

/// The real object host over the packages sheet with ONE trust record of `key` that holds, made by the person of the rig (as an admin
/// would import it; the rows have no other writer), and the real adapter over it: the adapter, the call of that person and the time.
fn person_trust(key: &SignedSecretKey) -> (ObjectTrustedKeys, Verified, u64) {
    let runtime = Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .unwrap(),
    );
    let host = runtime.block_on(open_host(":memory:", SHEET)).unwrap();
    let call = a_call();
    let grant = call.write().unwrap();
    let given = |pairs: &[(&str, String)]| -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(n, v)| ((*n).to_owned(), v.clone()))
            .collect()
    };
    let now = system_millis();
    let made = runtime
        .block_on(host.create(
            KEY_KIND,
            &given(&[
                ("title", "release".to_owned()),
                ("key", keys::typed(key).to_text()),
            ]),
            &grant,
            now,
        ))
        .unwrap();
    runtime
        .block_on(host.create(
            TRUST_KIND,
            &given(&[
                ("title", "release".to_owned()),
                ("key", made.id.to_string()),
                ("fingerprint", keys::fingerprint(key)),
                ("purpose", PURPOSE.to_owned()),
                ("valid-from", "0".to_owned()),
                ("valid-until", (now + 3_600_000).to_string()),
                ("revoked", "0".to_owned()),
            ]),
            &grant,
            now,
        ))
        .unwrap();
    let trusted = ObjectTrustedKeys::new(Box::new(HostTrustReads::new(host, runtime)));
    (trusted, call, u64::try_from(now / 1000).unwrap())
}

#[test]
fn the_trust_records_of_the_object_host_reach_the_operator_for_the_own_folder() {
    let key = keys::fresh("release");
    let (trusted, call, at) = person_trust(&key);
    let set = trusted.trusted(&call, TrustScope::OwnFolder, at).unwrap();
    assert_eq!(set.keys()[0].fingerprint(), keys::fingerprint(&key));
    let (seen, _tree) = install(Signed::by(&key), Box::new(trusted));
    assert_eq!(
        output(seen.answers[0].as_ref()).as_deref(),
        Some("installed clock 1.0.0")
    );
}

#[test]
fn a_persons_own_trust_record_does_not_open_an_install_for_the_machine() {
    let key = keys::fresh("release");
    let (trusted, call, at) = person_trust(&key);
    assert_eq!(
        trusted.trusted(&call, TrustScope::Machine, at).unwrap_err(),
        TrustRefusal::NoTrustedKey
    );
    // an install by plan (the helper installs for the machine) with the same record, a good signature and the real operator
    let runtime = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    std::fs::set_permissions(runtime.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let plans = PlanWriter::new(
        Box::new(ApproveAtOnce),
        Box::new(PlanPlace::below(runtime.path()).unwrap()),
        Box::new(FixedContext),
    );
    let tree = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let installer = installer_with(
        Box::new(Signed::by(&key)),
        tree.path(),
        openpgp(),
        Box::new(trusted),
    )
    .with_plans(plans);
    let seen = exchange(
        installer,
        Box::new(dev_records().unwrap()),
        Epoch::Heard,
        true,
        &[word(&[("offer", "clock")])],
    );
    assert_eq!(code(seen.answers[0].as_ref()), "not-trusted");
    assert_eq!(
        detail(seen.answers[0].as_ref()).as_deref(),
        Some("no-trusted-key")
    );
    // no plan was written (the folder of the plans is made by the place, and stays empty)
    let folder = runtime.path().join("freesynergy/install-plans");
    assert!(!folder.exists() || std::fs::read_dir(&folder).unwrap().next().is_none());
}

#[test]
fn only_the_owner_of_the_installation_installs() {
    use fs_core_value::Reference;
    use fs_door_client::OwnerRule;
    let key = keys::fresh("release");
    let call = a_call();
    let make = |owner: OwnerRule| {
        let tree = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let trusted = FixedTrustedKeys(vec![keys::record(&key)]);
        let installer = installer_owned(
            Box::new(Signed::by(&key)),
            tree.path(),
            openpgp(),
            Box::new(trusted),
            owner,
        );
        (installer, tree)
    };
    let (mine, _tree) = make(OwnerRule::new(call.stamp().caller().clone()));
    assert!(mine.install(&call, "clock").is_ok(), "the owner installs");
    let (other, tree) = make(OwnerRule::new(
        Reference::parse("person:someone-else").unwrap(),
    ));
    assert_eq!(other.install(&call, "clock").unwrap_err().code, "not-owner");
    assert!(!tree.path().join("current").exists());
}
