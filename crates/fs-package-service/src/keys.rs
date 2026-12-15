//! Pattern: Factory Method – the typed names of the package commands, checked once at the edge.

use fs_types::contract_name::{CheckedName as _, CommandKey, KindName};

/// The kind the package commands are about.
pub(crate) fn package_kind() -> KindName {
    KindName::parse("Package").expect("a kind name")
}

/// A command key of the contract, checked once at the edge.
pub(crate) fn command_key(text: &str) -> CommandKey {
    CommandKey::parse(text).expect("a command key")
}
