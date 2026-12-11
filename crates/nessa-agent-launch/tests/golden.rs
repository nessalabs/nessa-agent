use nessa_agent_launch::spec::{config_file, launch_spec, LaunchAgent, Placeholder};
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
        let agent = kind.agent();
        let name = agent.name();
        let spec = launch_spec(kind);
        kinds.insert(
            name.to_owned(),
            json!({
                "spec": serde_json::to_value(&spec).unwrap(),
                "configFile": config_file(&spec, &slot).map(|(_, text)| text),
            }),
        );
    }
    golden::assert_golden("sandbox-launch.json", &Value::Object(kinds));
}
