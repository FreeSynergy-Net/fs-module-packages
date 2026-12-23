//! Pattern: Unit test of one function - the job's sender is the person who asked, over the job's own connection.

use fs_kernel_interfaces::module::{
    Actor, Caller, Claimed, Connection, Context, ModuleSeat, ProgramName,
};
use fs_kernel_interfaces::object::ProfileRef;
use fs_kernel_interfaces::owner::fake::sample;
use fs_kernel_types::{CheckedName as _, ProviderName};

use super::job_sender;

fn caller() -> Caller {
    Caller::Connection {
        system_id: "1000".to_owned(),
        system_name: None,
    }
}

fn sender(window: &Connection) -> Context {
    Context::from_connection(caller(), Actor::Person, sample())
        .with_claimed(Claimed::new("installer", "i", "d"))
        .of_program(ProgramName::of_installed("fs-installer").unwrap())
        .over(window)
}

#[test]
fn the_person_is_kept_and_the_connection_is_the_jobs_own() {
    let window = Connection::new();
    let sender = sender(&window);
    let own = Connection::new();
    let job = job_sender(&sender, &own).unwrap();
    drop(window);

    assert_eq!(job.caller(), sender.caller());
    assert_eq!(job.person(), sender.person());
    assert_eq!(job.claimed(), sender.claimed());
    assert_eq!(job.program(), sender.program());
    assert!(job.in_person());
    assert!(job.link().living() && job.link().same(&own.link()));
    // Another connection of the same person is not the job's: it cannot add to or commit its transaction.
    assert!(!job.link().same(&Connection::new().link()));
    drop(own);
    assert!(!job.link().living());
}

#[test]
fn a_run_a_module_seat_or_a_bot_gets_no_job_sender() {
    let window = Connection::new();
    let own = Connection::new();
    let seat = ModuleSeat::verified_by_door(ProviderName::parse("catalog").unwrap()).unwrap();
    for refused in [
        sender(&window).in_run(ProfileRef::named("runner").unwrap()),
        sender(&window).as_module_seat(seat),
        Context::from_connection(caller(), Actor::Bot, sample()).over(&window),
    ] {
        assert!(job_sender(&refused, &own).is_err());
    }
}
