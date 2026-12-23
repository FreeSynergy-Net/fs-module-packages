//! Pattern: black-box test of the packed catalog files.

use fs_kernel_module::{CommandKind, declaration, read_commands};
use fs_package_service::type_registry;

const COMMANDS: &str = include_str!("../../../catalog/commands.json");

#[test]
fn every_command_is_for_a_person_only_and_declared_completely() {
    let commands = read_commands(COMMANDS, |_| CommandKind::Record).expect("reads");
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

/// The starter reads module catalogs with the 0.7 reader, which refuses a whole file over one retired word.
#[test]
fn the_reader_of_the_0_7_line_takes_the_file_too() {
    let commands =
        fs_kernel_module::read_commands(COMMANDS, |_| fs_kernel_module::CommandKind::Record)
            .expect("reads");
    fs_kernel_module::declaration(&commands).expect("complete");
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
