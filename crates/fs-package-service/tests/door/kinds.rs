//! Pattern: Factory - the commands and kinds the tests send.

use fs_kernel_interfaces::object::{CheckedName as _, Command, CommandKey, KindName};

/// The command `key` for the object of `kind` named nowhere yet.
pub fn command_of(kind: &str, key: &str) -> Command {
    Command::new(
        KindName::parse(kind).expect("a kind"),
        "Update",
        &CommandKey::parse(key).expect("a command key"),
    )
}

/// The kind the rows of `scope` are.
pub fn kind_of(scope: &str) -> KindName {
    let kind = if scope == "job" {
        "PackageJob"
    } else {
        "Package"
    };
    KindName::parse(kind).expect("a kind")
}
