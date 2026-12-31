//! Rows of the read port the starter asks: what is installed of a program, read from the installed record as the person who asks. The
//! record is written by the real keeper over a real object host (in this process, a file store); the port gives the program's version,
//! frontends, engine and module needs back as plain values, or one closed word and no facts.
//!
//! Pattern: Conformance rows – write with the keeper, read with the port.

#![cfg(unix)]

mod support;

use std::sync::Arc;

use fs_door_client::Verified;
use fs_package_core_service::host_records::HostRecords;
use fs_package_core_service::installed_programs::{
    InstalledFrontend, InstalledNeed, InstalledNeeds, InstalledPrograms, ProgramRefusal,
    program_of_record,
};
use fs_package_core_service::program_read::{
    FRONTEND_MISSING, MISMATCH, MISSING, NEEDS_NOT_DECLARED, ProgramFact, REFUSED,
};
use fs_package_core_service::record::{InstalledFacts, RecordPort};
use fs_package_core_service::record_host::{SHEET, open_host, system_millis};
use support::a_call;

fn keeper() -> HostRecords {
    let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let store = folder.path().join("records.db");
    let store = store.to_str().unwrap().to_owned();
    std::mem::forget(folder);
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let host = runtime.block_on(open_host(&store, SHEET)).unwrap();
    HostRecords::new(host, Arc::new(runtime), system_millis)
}

fn write(keeper: &HostRecords, call: &Verified, package: &str, program: &ProgramFact) {
    keeper
        .installed(
            call,
            &InstalledFacts {
                program,
                package,
                version: "0.0.1",
                digest: "sha256:abc",
            },
        )
        .unwrap();
}

fn read(
    program: &ProgramFact,
) -> Result<fs_package_core_service::installed_programs::InstalledProgram, ProgramRefusal> {
    let (keeper, call) = (keeper(), a_call());
    write(&keeper, &call, "fs-contacts", program);
    keeper.installed_program(&call, "contacts")
}

fn good() -> ProgramFact {
    ProgramFact::Read {
        frontends: "contacts-list engine=fs-engine-blinc-window (start);contacts-card".to_owned(),
        modules: "person >=0.0.5, <0.1.0;groups >=0.2.0, <0.3.0".to_owned(),
        sha256: "ab".repeat(32),
    }
}

#[test]
fn what_the_installer_wrote_reads_back_as_plain_values() {
    let got = read(&good()).unwrap();
    assert_eq!(got.package, "fs-contacts");
    assert_eq!(got.version, "0.0.1");
    assert_eq!(got.sha256, "ab".repeat(32));
    assert_eq!(
        got.frontends,
        vec![
            InstalledFrontend {
                name: "contacts-list".into(),
                start: true,
                engine: Some("fs-engine-blinc-window".into())
            },
            InstalledFrontend {
                name: "contacts-card".into(),
                start: false,
                engine: None
            },
        ]
    );
    assert_eq!(
        got.needs,
        InstalledNeeds::Declared(vec![
            InstalledNeed {
                module: "person".into(),
                requires: ">=0.0.5, <0.1.0".into()
            },
            InstalledNeed {
                module: "groups".into(),
                requires: ">=0.2.0, <0.3.0".into()
            },
        ])
    );
}

#[test]
fn a_program_that_names_no_module_says_the_needs_are_not_declared() {
    let program = ProgramFact::Read {
        frontends: "contacts-list (start)".to_owned(),
        modules: NEEDS_NOT_DECLARED.to_owned(),
        sha256: "cd".repeat(32),
    };
    assert_eq!(read(&program).unwrap().needs, InstalledNeeds::NotDeclared);
}

#[test]
fn a_program_nobody_installed_is_not_installed() {
    let (keeper, call) = (keeper(), a_call());
    assert_eq!(
        keeper.installed_program(&call, "contacts"),
        Err(ProgramRefusal("not-installed"))
    );
    // another package's record does not answer for this program
    write(&keeper, &call, "fs-other", &good());
    assert_eq!(
        keeper.installed_program(&call, "contacts"),
        Err(ProgramRefusal("not-installed"))
    );
}

#[test]
fn the_word_the_install_left_is_the_word_and_no_facts() {
    for word in [
        REFUSED,
        MISSING,
        MISMATCH,
        FRONTEND_MISSING,
        "frontend-refused",
    ] {
        assert_eq!(
            read(&ProgramFact::Word(word)),
            Err(ProgramRefusal(word)),
            "{word}"
        );
    }
}

fn record(changes: &[(&str, Option<&str>)]) -> Vec<(String, String)> {
    let mut fields: Vec<(String, String)> = [
        ("installed", "1"),
        ("program", "read"),
        ("package", "fs-contacts"),
        ("version", "0.0.1"),
        ("program-sha256", "ab"),
        ("program-frontends", "contacts-list (start)"),
        ("program-modules", "person >=0.0.5, <0.1.0"),
    ]
    .iter()
    .map(|(name, text)| ((*name).to_owned(), (*text).to_owned()))
    .collect();
    for (name, text) in changes {
        fields.retain(|(field, _)| field != name);
        if let Some(text) = text {
            fields.push(((*name).to_owned(), (*text).to_owned()));
        }
    }
    fields
}

#[test]
fn a_record_that_is_not_in_the_shape_written_is_unreadable_never_guessed() {
    assert!(program_of_record(&record(&[])).is_ok());
    let unreadable = Err(ProgramRefusal("record-unreadable"));
    for changes in [
        vec![("program", None)],
        vec![("program", Some("something-else"))],
        vec![("version", None)],
        vec![("program-sha256", None)],
        vec![("program-frontends", None)],
        vec![("program-frontends", Some(""))],
        vec![("program-frontends", Some("a b (start)"))],
        vec![("program-frontends", Some("a;;b"))],
        vec![("program-frontends", Some("a engine= (start)"))],
        vec![("program-modules", None)],
        vec![("program-modules", Some("person"))],
        vec![("program-modules", Some("person >=1;"))],
    ] {
        assert_eq!(
            program_of_record(&record(&changes)),
            unreadable,
            "{changes:?}"
        );
    }
}

#[test]
fn a_record_that_is_not_installed_any_more_is_not_installed() {
    assert_eq!(
        program_of_record(&record(&[("installed", Some("0"))])),
        Err(ProgramRefusal("not-installed"))
    );
    assert_eq!(
        program_of_record(&record(&[("installed", None)])),
        Err(ProgramRefusal("not-installed"))
    );
}
