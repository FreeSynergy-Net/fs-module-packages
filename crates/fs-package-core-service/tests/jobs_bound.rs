//! Rows of the job table's bound: it keeps at most `MAX_JOBS`, forgets the oldest finished job first, and starts nothing while all of
//! them run.
//!
//! Pattern: Conformance rows – each row names the one thing it proves.

use fs_package_core_service::jobs::{Jobs, MAX_JOBS, State};

#[test]
fn the_table_forgets_the_oldest_finished_job_and_never_grows_past_its_bound() {
    let jobs = Jobs::default();
    for n in 0..MAX_JOBS {
        let number = jobs.start(&format!("offer-{n}")).unwrap();
        jobs.end(number, State::Done);
    }
    assert_eq!(jobs.all().len(), MAX_JOBS);
    let next = jobs.start("one-more").unwrap();
    assert_eq!(jobs.all().len(), MAX_JOBS, "one forgotten for the new one");
    assert_eq!(jobs.all()[0].offer, "offer-1", "the oldest went first");
    jobs.end(next, State::Done);
    assert_eq!(jobs.all().last().unwrap().offer, "one-more");
}

#[test]
fn a_table_full_of_running_jobs_starts_nothing_and_ending_a_forgotten_job_is_harmless() {
    let jobs = Jobs::default();
    for n in 0..MAX_JOBS {
        assert!(jobs.start(&format!("offer-{n}")).is_some());
    }
    assert_eq!(jobs.start("late"), None);
    assert_eq!(jobs.all().len(), MAX_JOBS);
    jobs.end(MAX_JOBS + 5, State::Done);
    assert!(jobs.all().iter().all(|job| job.state == State::Running));
}
