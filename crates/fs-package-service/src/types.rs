//! The types of the module.
//!
//! Pattern: Registry (`TypeRegistry`), written to `catalog/types.bin` by its own `catalog_file`.

use fs_kernel_types::{BasicType, FieldDescription, TypeDescription, TypeRegistry};

fn described(name: &str, standard: &str, fields: &[&str]) -> TypeDescription {
    fields.iter().fold(
        TypeDescription::new(name, "packages", standard, "packages"),
        |t, field| {
            t.field(
                FieldDescription::new(field, BasicType::Text)
                    .label(&format!("packages.{field}"))
                    .read_only(),
            )
        },
    )
}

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
        ),
        described(
            "PackageJob",
            "ActivityStreams 2.0",
            &["label", "command", "state", "reason", "why", "with"],
        ),
    ] {
        all.add(one).expect("two different types");
    }
    all
}
