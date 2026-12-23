//! Pattern: black-box test of the packed catalog files.

use fs_kernel_module::{CommandKind, ModuleCatalog, declaration};
use fs_package_service::type_registry;

const COMMANDS: &str = include_str!("../../../catalog/commands.json");

#[test]
fn every_command_is_for_a_person_only_and_declared_completely() {
    let commands = ModuleCatalog::parse(COMMANDS)
        .expect("reads")
        .declared_commands(|_| CommandKind::Record);
    let declared = declaration(&commands).expect("complete");
    let mut keys: Vec<&str> = declared.keys().collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "job.cancel",
            "package.install",
            "package.open",
            "package.uninstall",
            "package.update"
        ]
    );
    let file: serde_json::Value = serde_json::from_str(COMMANDS).expect("json");
    for one in file["commands"].as_array().expect("a list") {
        assert_eq!(one["human_only"], true, "{}", one["capability"]);
    }
}

/// The one typed reader of the 0.9 line (`ModuleCatalog::parse`) takes the file too.
#[test]
fn the_reader_of_the_0_9_line_takes_the_file_too() {
    let commands = ModuleCatalog::parse(COMMANDS)
        .expect("reads")
        .declared_commands(|_| CommandKind::Record);
    declaration(&commands).expect("complete");
    let expecting: Vec<String> = commands
        .iter()
        .filter(|c| c.expect.is_required())
        .map(|c| c.key.to_string())
        .collect();
    assert_eq!(expecting, ["package.install"]);
}

#[test]
fn the_packed_types_are_those_of_the_registry() {
    let packed = include_bytes!("../../../catalog/types.bin");
    let written = type_registry().catalog_file();
    if std::env::var_os("FS_WRITE_TYPES").is_some() {
        std::fs::write(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../catalog/types.bin"),
            &written,
        )
        .expect("written");
        return;
    }
    assert_eq!(packed.as_slice(), written.as_slice());
}
