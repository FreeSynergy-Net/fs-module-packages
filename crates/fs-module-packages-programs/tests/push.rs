//! The call and the order of the programs push, on a pretended workflow host.

use std::cell::RefCell;

use fs_core_value::{CheckedName, ProgramName};
use fs_module_packages_programs::{
    MAX_PROGRAMS, ProgramsCall, ProgramsRefusal, Push, PushRefusal, WorkflowHost,
};
use fs_module_packages_system::PackageName;

fn package() -> PackageName {
    PackageName::new("net.freesynergy.clock").unwrap()
}

fn programs(names: &[&str]) -> Vec<ProgramName> {
    names
        .iter()
        .map(|n| ProgramName::parse(n).unwrap())
        .collect()
}

#[derive(Default)]
struct Host {
    calls: RefCell<Vec<String>>,
    refuse: bool,
}

impl WorkflowHost for Host {
    fn install(&self, call: &ProgramsCall) -> Result<(), PushRefusal> {
        self.calls.borrow_mut().push(format!(
            "install {} [{}]",
            call.package().as_str(),
            call.programs_text()
        ));
        if self.refuse {
            Err(PushRefusal::Refused)
        } else {
            Ok(())
        }
    }

    fn uninstall(&self, package: &PackageName) -> Result<(), PushRefusal> {
        self.calls
            .borrow_mut()
            .push(format!("uninstall {}", package.as_str()));
        if self.refuse {
            Err(PushRefusal::Unreachable)
        } else {
            Ok(())
        }
    }
}

#[test]
fn the_programs_travel_as_one_text_with_single_spaces_in_declaration_order() {
    let call = ProgramsCall::new(package(), programs(&["clock", "alarm"])).unwrap();
    assert_eq!(call.programs_text(), "clock alarm");
    assert_eq!(call.programs().len(), 2);
}

#[test]
fn a_call_has_one_to_sixteen_programs_and_no_duplicate() {
    assert_eq!(
        ProgramsCall::new(package(), vec![]),
        Err(ProgramsRefusal::None)
    );
    let many: Vec<String> = (0..=MAX_PROGRAMS).map(|n| format!("p{n}")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    assert_eq!(
        ProgramsCall::new(package(), programs(&many)),
        Err(ProgramsRefusal::TooMany)
    );
    assert!(ProgramsCall::new(package(), programs(&many[..MAX_PROGRAMS])).is_ok());
    assert_eq!(
        ProgramsCall::new(package(), programs(&["clock", "alarm", "clock"])),
        Err(ProgramsRefusal::Twice("clock".into()))
    );
}

#[test]
fn a_package_that_owns_no_program_makes_no_call() {
    let host = Host::default();
    Push::to(&host).after_install(None).unwrap();
    assert!(host.calls.borrow().is_empty());
}

#[test]
fn the_call_goes_after_the_install_with_the_programs_of_the_call_only() {
    let host = Host::default();
    let call = ProgramsCall::new(package(), programs(&["clock"])).unwrap();
    Push::to(&host).after_install(Some(&call)).unwrap();
    assert_eq!(
        *host.calls.borrow(),
        ["install net.freesynergy.clock [clock]"]
    );
}

#[test]
fn a_refused_install_is_reported_so_the_caller_rolls_back() {
    let host = Host {
        refuse: true,
        ..Host::default()
    };
    let call = ProgramsCall::new(package(), programs(&["clock"])).unwrap();
    assert_eq!(
        Push::to(&host).after_install(Some(&call)),
        Err(PushRefusal::Refused)
    );
}

#[test]
fn a_failed_uninstall_is_reported_so_the_files_stay() {
    let host = Host {
        refuse: true,
        ..Host::default()
    };
    assert_eq!(
        Push::to(&host).before_remove(&package()),
        Err(PushRefusal::Unreachable)
    );
    assert_eq!(*host.calls.borrow(), ["uninstall net.freesynergy.clock"]);
}
