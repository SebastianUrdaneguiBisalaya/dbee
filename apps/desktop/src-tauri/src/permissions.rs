//! Fails when a registered command could not be called: Tauri rejects one that
//! `build.rs` does not declare or the capabilities do not allow.

const HANDLER: &str = include_str!("lib.rs");
const BUILD: &str = include_str!("../build.rs");
const CAPABILITIES: &str = include_str!("../capabilities/default.json");

fn registered() -> Vec<&'static str> {
    let (_, list) = HANDLER.split_once("generate_handler![").unwrap();
    let (list, _) = list.split_once(']').unwrap();
    list.split(',')
        .filter_map(|path| path.trim().rsplit("::").next())
        .filter(|name| !name.is_empty())
        .collect()
}

#[test]
fn every_command_can_be_called() {
    let commands = registered();
    assert!(commands.contains(&"list_connections"), "{commands:?}");
    for command in commands {
        assert!(
            BUILD.contains(&format!("\"{command}\"")),
            "{command} is missing from build.rs"
        );
        let permission = format!("\"allow-{}\"", command.replace('_', "-"));
        assert!(
            CAPABILITIES.contains(&permission),
            "{permission} is missing from the capabilities"
        );
    }
}
