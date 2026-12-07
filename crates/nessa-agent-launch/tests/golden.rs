//! AGENT-003 (b): the sandbox launch spec and the files it writes keep
//! today's bytes for every sandbox launch kind.
use nessa_agent_launch::spec::{codex_config_file, launch_spec, LaunchAgent, Placeholder};
use serde_json::{json, Map, Value};

#[path = "../../../verification/agents/golden.rs"]
mod golden;

const KINDS: [(&str, LaunchAgent); 2] = [
    ("claude", LaunchAgent::Claude),
    ("codex", LaunchAgent::Codex),
];

fn slot(slot: Placeholder) -> String {
    format!("<{slot:?}>")
}

#[test]
fn spec_agent_003_golden_unchanged_sandbox_launch() {
    let mut kinds = Map::new();
    for (name, kind) in KINDS {
        let spec = launch_spec(kind);
        kinds.insert(
            name.to_owned(),
            json!({
                "spec": serde_json::to_value(&spec).unwrap(),
                "configFile": codex_config_file(&spec, &slot),
            }),
        );
    }
    golden::assert_golden("sandbox-launch.json", &Value::Object(kinds));
}
