use nessa_agent_launch::spec::{codex_config_file, launch_spec, LaunchAgent, Placeholder};
use serde_json::{json, Map, Value};

#[path = "../../../verification/agents/golden.rs"]
mod golden;

fn slot(slot: Placeholder) -> String {
    format!("<{slot:?}>")
}

#[test]
fn spec_agent_003_golden_unchanged_sandbox_launch() {
    let mut kinds = Map::new();
    for kind in LaunchAgent::all() {
        let name = kind.agent().name();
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
