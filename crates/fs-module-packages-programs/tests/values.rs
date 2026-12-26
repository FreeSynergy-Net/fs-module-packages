//! The values of the contract: generation, key, bounds, package kind and its family table, the call and the line of a sync page.
//!
//! Pattern: Test (rows of the value objects).
use std::time::Duration;

use fs_core_value::{CheckedName, ProgramName};
use fs_module_packages_programs::{
    Actor, Bounds, BoundsData, BoundsRefusal, Generation, JobKey, JobKeyRefusal, LEAST_CAPACITY,
    MAX_PROGRAMS, Owner, PackageKind, ParentCall, ProgramsCall, ProgramsRefusal, SyncEntry,
    VerifiedCall, page_line,
};
use fs_module_packages_system::PackageName;

fn owner() -> Owner {
    let kind = PackageKind::known().next().expect("a known kind");
    Owner::new(kind, PackageName::new("net.freesynergy.clock").unwrap())
}

fn programs(names: &[&str]) -> Vec<ProgramName> {
    names
        .iter()
        .map(|n| ProgramName::parse(n).unwrap())
        .collect()
}

#[test]
fn a_generation_only_goes_up() {
    let first = Generation::NONE.raised().unwrap();
    assert!(first > Generation::NONE);
    assert_eq!(first.value(), 1);
    assert_eq!(Generation::stored(u64::MAX).raised(), None);
}

#[test]
fn a_key_is_32_lower_case_hex_digits_and_reads_back() {
    let key = JobKey::from_bytes([0xab; 16]);
    assert_eq!(key.text(), "ab".repeat(16));
    assert_eq!(JobKey::parse(&key.text()), Ok(key));
    assert_eq!(JobKey::from_bytes([0; 16]).text(), "0".repeat(32));
    assert_eq!(JobKey::parse("ab"), Err(JobKeyRefusal::Length));
    assert_eq!(
        JobKey::parse(&"AB".repeat(16)),
        Err(JobKeyRefusal::Character)
    );
    assert_eq!(
        JobKey::parse(&"+1".repeat(16)),
        Err(JobKeyRefusal::Character)
    );
}

#[test]
fn the_bounds_refuse_a_time_box_smaller_than_the_retries() {
    let bounds = Bounds::default();
    assert_eq!(bounds.retries(), 3);
    assert_eq!(bounds.job_time_box(), Duration::from_secs(30));
    assert_eq!(bounds.call(), Duration::from_secs(5));
    assert_eq!(bounds.stale_journal(), Duration::from_hours(7 * 24));
    assert_eq!(bounds.data().stage, Duration::from_hours(1));
    assert_eq!(
        (
            bounds.data().page_packages,
            bounds.data().page_bytes,
            bounds.data().pages
        ),
        (15, 1024, 128)
    );
    let small = BoundsData {
        job_time_box: Duration::from_secs(14),
        ..BoundsData::default()
    };
    assert_eq!(Bounds::new(small), Err(BoundsRefusal::TimeBoxTooSmall));
    let exact = BoundsData {
        job_time_box: Duration::from_secs(15),
        ..BoundsData::default()
    };
    assert!(Bounds::new(exact).is_ok());
    let no_page = BoundsData {
        page_packages: 0,
        ..BoundsData::default()
    };
    assert_eq!(Bounds::new(no_page), Err(BoundsRefusal::PageBoundZero));
}

#[test]
fn a_sync_must_hold_at_least_the_least_capacity() {
    assert_eq!(Bounds::default().capacity(), 15 * 128);
    assert!(Bounds::default().capacity() >= LEAST_CAPACITY);
    let old_default = BoundsData {
        pages: 64,
        ..BoundsData::default()
    };
    assert_eq!(
        Bounds::new(old_default),
        Err(BoundsRefusal::CapacityTooSmall),
        "15 x 64 = 960 packages is below the least capacity"
    );
    let just = BoundsData {
        page_packages: 10,
        pages: 100,
        ..BoundsData::default()
    };
    assert_eq!(Bounds::new(just).map(|bounds| bounds.capacity()), Ok(1000));
}

#[test]
fn a_kind_is_one_of_the_known_names_and_the_family_table_says_where_it_fits() {
    for kind in PackageKind::known() {
        assert_eq!(PackageKind::parse(kind.text()), Ok(kind.clone()));
    }
    assert!(PackageKind::parse("Rpm").is_err());
    assert!(PackageKind::parse("").is_err());
    let table: Vec<(&str, PackageKind)> = PackageKind::family_table().collect();
    assert_ne!(table.len(), 0);
    for (family, kind) in &table {
        assert!(kind.fits_family(family), "{family} {kind}");
    }
    let root = table
        .iter()
        .find(|(family, _)| *family == "os")
        .map(|(_, kind)| kind.clone());
    let named: Vec<&str> = table.iter().map(|(family, _)| *family).collect();
    for (family, kind) in &table {
        if *family != "os" {
            for other in named
                .iter()
                .filter(|other| **other != *family && **other != "os")
            {
                assert!(!kind.fits_family(other), "{kind} must not fit {other}");
            }
        }
    }
    let root = root.expect("the root family names a kind");
    assert!(named.iter().all(|family| root.fits_family(family)));
}

#[test]
fn the_programs_travel_in_declaration_order_one_to_sixteen_and_no_duplicate() {
    let call = ProgramsCall::new(owner(), programs(&["clock", "alarm"])).unwrap();
    assert_eq!(call.programs_text(), "clock alarm");
    assert_eq!(
        ProgramsCall::new(owner(), vec![]),
        Err(ProgramsRefusal::None)
    );
    let many: Vec<String> = (0..=MAX_PROGRAMS).map(|n| format!("p{n}")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    assert_eq!(
        ProgramsCall::new(owner(), programs(&many)),
        Err(ProgramsRefusal::TooMany)
    );
    assert!(ProgramsCall::new(owner(), programs(&many[..MAX_PROGRAMS])).is_ok());
    assert_eq!(
        ProgramsCall::new(owner(), programs(&["clock", "alarm", "clock"])),
        Err(ProgramsRefusal::Twice("clock".into()))
    );
}

#[test]
fn a_page_line_is_kind_package_generation_and_the_programs_with_tabs() {
    let call = ProgramsCall::new(owner(), programs(&["clock", "alarm"])).unwrap();
    let entry = SyncEntry {
        generation: Generation::stored(7),
        programs: call,
    };
    let kind = owner().kind;
    assert_eq!(
        page_line(&entry),
        format!("{kind}\tnet.freesynergy.clock\t7\tclock,alarm")
    );
}

struct DoorVerified;

impl VerifiedCall for DoorVerified {
    fn call(&self) -> &'static str {
        "call-7"
    }

    fn actor(&self) -> Actor {
        Actor::AiActor
    }
}

#[test]
fn a_parent_is_built_from_a_verified_call_and_carries_exactly_its_call_and_actor() {
    let parent = ParentCall::of(&DoorVerified);
    assert_eq!(parent.call(), "call-7");
    assert_eq!(parent.actor(), Actor::AiActor);
}
