//! The types of the module.
//!
//! Pattern: Registry (`TypeRegistry`), written to `catalog/types.bin` by its own `catalog_file`.

use fs_kernel_types::{BasicType, FieldDescription, TypeDescription, TypeRegistry};

/// The type with one read-only field per name; the field `state` is a choice of `states` when there are any.
fn described(
    name: &str,
    standard: &str,
    fields: &[&str],
    states: &[&'static str],
) -> TypeDescription {
    fields.iter().fold(
        TypeDescription::new(name, "packages", standard, "packages"),
        |t, field| {
            let one = if *field == "state" && !states.is_empty() {
                FieldDescription::new(field, BasicType::Choice).choices(states)
            } else {
                FieldDescription::new(field, BasicType::Text)
            };
            t.field(one.label(&format!("packages.{field}")).read_only())
        },
    )
}

/// The states a package row says (`pages.rs`, `outside.rs`); each has a word `enum-package-state-<state>` and its meaning
/// `enum-package-state-<state>-meaning` in `texts/*.mf2`.
pub const PACKAGE_STATES: [&str; 5] = [
    "installed",
    "changed",
    "absent",
    "not-ours",
    "not-confirmed",
];

/// The types `Package` and `PackageJob`.
///
/// # Panics
/// Never: the names are constants and different.
#[must_use]
pub fn type_registry() -> TypeRegistry {
    let mut all = TypeRegistry::new();
    for one in [
        described(
            "Package",
            "AppStream",
            &["label", "version", "state", "system", "with", "reason"],
            &PACKAGE_STATES,
        ),
        described(
            "PackageJob",
            "ActivityStreams 2.0",
            &["label", "command", "state", "reason", "why", "with"],
            &[],
        ),
    ] {
        all.add(one).expect("two different types");
    }
    all
}
