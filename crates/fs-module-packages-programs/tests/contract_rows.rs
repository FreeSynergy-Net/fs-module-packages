//! The rows of the programs push on the package host side: the real processes keep each row, and each row turns red for its mutant.
//!
//! Pattern: Test (conformance rows of the kit, run over the real processes and over the mutants).
#![cfg(feature = "kit")]

use fs_module_packages_programs::kit::{self, HostMutant, Mutant, Real, Subject};

type Row = fn(&dyn Subject, HostMutant) -> Vec<&'static str>;

fn holds(row: Row) {
    assert_eq!(row(&Real, HostMutant::None), Vec::<&str>::new());
}

fn red(row: Row, mutant: Mutant) {
    assert_ne!(
        row(&mutant, HostMutant::None),
        Vec::<&str>::new(),
        "{mutant:?}"
    );
}

fn red_on_host(row: Row, host: HostMutant) {
    assert_ne!(row(&Real, host), Vec::<&str>::new(), "{host:?}");
}

#[test]
fn an_install_writes_the_record_before_the_commit_with_the_declared_programs() {
    holds(kit::install_in_order);
    red(kit::install_in_order, Mutant::FromFolder);
    red(kit::install_in_order, Mutant::CommitBeforeRecord);
}

#[test]
fn a_refused_install_is_rolled_back_with_nothing_journalled() {
    holds(kit::refusal_rolls_back);
    red(kit::refusal_rolls_back, Mutant::KeepFiles);
}

#[test]
fn a_retry_is_the_same_call_with_the_same_key() {
    holds(kit::retry_keeps_the_key);
    red(kit::retry_keeps_the_key, Mutant::NewKeyOnRetry);
}

#[test]
fn an_unanswered_stage_is_undone_and_an_accepted_undo_journals_nothing() {
    holds(kit::undo_accepted);
    red(kit::undo_accepted, Mutant::NoUndo);
}

#[test]
fn an_unanswered_undo_journals_one_withdraw_and_the_files_go_anyway() {
    holds(kit::withdraw_pending);
    red(kit::withdraw_pending, Mutant::KeepFiles);
}

#[test]
fn no_flow_runs_for_a_list_that_was_never_committed() {
    holds(kit::nothing_ran);
    red(kit::nothing_ran, Mutant::TrustUnreachable);
}

#[test]
fn an_old_attempt_never_undoes_a_newer_install() {
    holds(kit::old_attempts_lose);
    red(kit::old_attempts_lose, Mutant::ReplayCurrentGeneration);
    red_on_host(kit::old_attempts_lose, HostMutant::NoGenerationCompare);
}

#[test]
fn a_new_install_supersedes_a_lower_withdraw_in_the_write_of_its_job() {
    holds(kit::install_supersedes);
    red(kit::install_supersedes, Mutant::SupersedeApart);
}

#[test]
fn the_sync_after_a_hello_removes_what_the_package_host_no_longer_has() {
    holds(kit::sync_removes_the_rest);
    red_on_host(kit::sync_removes_the_rest, HostMutant::SyncOnlyAdds);
}

#[test]
fn an_uninstall_sends_the_word_before_the_files_and_a_failure_keeps_the_package() {
    holds(kit::word_before_files);
    red(kit::word_before_files, Mutant::FilesFirst);
}

#[test]
fn a_package_without_programs_makes_no_call() {
    holds(kit::no_programs_no_call);
    red(kit::no_programs_no_call, Mutant::WordWithoutPrograms);
}

#[test]
fn the_adapter_does_not_start_when_a_word_is_missing_from_the_catalog() {
    holds(kit::catalog_has_every_word);
    red(kit::catalog_has_every_word, Mutant::ThreeWords);
}

#[test]
fn an_install_of_an_ai_actor_stays_marked_at_the_workflow_host() {
    holds(kit::origin_stays_marked);
    red(kit::origin_stays_marked, Mutant::SeatStampInJob);
}

#[test]
fn a_refused_seat_is_a_definite_answer() {
    holds(kit::seat_refusal_is_definite);
    red(kit::seat_refusal_is_definite, Mutant::SeatAsUnreachable);
}

#[test]
fn a_stale_sync_changes_nothing_and_jobs_and_syncs_share_one_lock() {
    holds(kit::stale_sync_and_one_lock);
    red(kit::stale_sync_and_one_lock, Mutant::SyncWithoutLock);
    red_on_host(kit::stale_sync_and_one_lock, HostMutant::NoTableCompare);
    red_on_host(
        kit::stale_sync_and_one_lock,
        HostMutant::NoGenerationCompare,
    );
}

#[test]
fn a_new_install_drains_the_journal_first() {
    holds(kit::install_drains_first);
    red(kit::install_drains_first, Mutant::NoDrainFirst);
}

#[test]
fn the_sync_goes_in_pages_in_order_and_stops_at_a_failed_page() {
    holds(kit::pages_in_order);
    red(kit::pages_in_order, Mutant::PagesAfterFailure);
    red(kit::pages_in_order, Mutant::NoPackageBound);
}

#[test]
fn a_late_old_sync_cannot_remove_a_newer_install() {
    holds(kit::late_sync_refused);
    red_on_host(kit::late_sync_refused, HostMutant::CompareOnlyApplied);
}

#[test]
fn a_hello_during_a_job_is_busy_and_its_sync_follows_the_job_once() {
    holds(kit::hello_during_a_job);
    red(kit::hello_during_a_job, Mutant::HelloWaits);
    red(kit::hello_during_a_job, Mutant::FlagLost);
}

#[test]
fn of_two_hellos_at_the_same_moment_exactly_one_sends_the_sync() {
    holds(kit::two_hellos_at_once);
    red(kit::two_hellos_at_once, Mutant::SpacingApart);
}

#[test]
fn a_table_over_the_capacity_sends_nothing_and_is_a_notice() {
    holds(kit::over_the_capacity);
    red(kit::over_the_capacity, Mutant::CutTable);
}

#[test]
fn the_outcome_of_the_sync_a_job_sends_for_a_busy_hello_is_on_the_health_board() {
    holds(kit::deferred_outcome_shown);
    red(kit::deferred_outcome_shown, Mutant::DropDeferredOutcome);
}

#[test]
fn a_later_sync_replaces_an_earlier_failure_on_the_health_board() {
    holds(kit::later_sync_overwrites);
    red(kit::later_sync_overwrites, Mutant::KeepFirst);
}

#[test]
fn a_fault_of_the_store_is_shown_as_a_store_fault() {
    holds(kit::fault_is_shown);
    red(kit::fault_is_shown, Mutant::FaultAsAccepted);
}

#[test]
fn a_used_up_table_generation_is_shown_as_generation_used_up() {
    holds(kit::used_up_is_shown);
    red(kit::used_up_is_shown, Mutant::UsedUpAsFault);
}

#[test]
fn a_hello_after_the_clock_went_back_is_not_blocked() {
    holds(kit::clock_back_does_not_block);
    red(kit::clock_back_does_not_block, Mutant::BackwardsBlocks);
}
