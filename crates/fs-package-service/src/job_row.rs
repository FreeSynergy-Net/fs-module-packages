//! Pattern: Adapter - one job as the row of a page: its words, the code of its reason and the sentence for the person.

use fs_kernel_interfaces::module::{RecordView, Value};

use crate::handlers::offered_on_job;
use crate::jobs::Job;
use crate::shown::listed;
use crate::why;

/// The row of `job`; `view` makes a row of an id and its values.
pub(crate) fn of(job: &Job, view: fn(&str, Vec<Value>) -> RecordView) -> RecordView {
    let mut row = view(
        &job.id.0,
        vec![
            Value::new("label", job.package.as_str()),
            Value::new("command", &job.command),
            Value::new("state", job.progress.word()),
            Value::new("reason", job.progress.reason()),
            why::of_job(&job.progress, job.package.as_str()),
            Value::new("with", &listed(&job.with)),
        ],
    );
    row.may = offered_on_job(job);
    row
}
