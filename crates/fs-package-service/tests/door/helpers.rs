//! Small helpers of the door tests: a package command and a page of rows.

use fs_interfaces::module::{PageQuery, RecordView};
use fs_interfaces::object::{Command, Dispatch};
use fs_types::contract_name::{CheckedName as _, CommandKey, KindName};

pub(crate) fn command(key: &str, record: &str) -> Command {
    Command::new(
        KindName::parse("Package").unwrap(),
        "Update",
        &CommandKey::parse(key).unwrap(),
    )
    .on(record)
}

pub(crate) async fn rows(link: &dyn Dispatch, scope: &str) -> Vec<RecordView> {
    let mut query = PageQuery::default();
    "rows@1.0.0".clone_into(&mut query.form);
    scope.clone_into(&mut query.scope);
    link.page(&KindName::parse("Package").unwrap(), query)
        .await
        .unwrap()
        .records
}
