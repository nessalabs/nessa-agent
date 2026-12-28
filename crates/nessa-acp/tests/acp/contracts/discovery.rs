use super::live::live_config;
use super::support::*;
use crate::vendors::discovery::LocalDiscovery;
use nessa_agent_ports::model_catalog::ModelChoices;
use nessa_types::agents::{launch::AdmitAll, AgentId};
use std::os::unix::fs::PermissionsExt;

const STAND_IN: &str = r#"#!/usr/bin/env python3
import json, os, sys
def say(message): print(json.dumps(message), flush=True)
native = "--input-format" in sys.argv
answers = os.environ["NESSA_STAND_IN_NATIVE"]
for line in sys.stdin:
    asked = json.loads(line)
    if native:
        assert asked["request"] == {"subtype": "initialize"}, asked
        if answers == "exits": sys.exit(1)
        say({"type": "system", "subtype": "status"})
        say({"type": "control_response", "response": {
            "subtype": answers, "request_id": asked["request_id"],
            "response": {"models": [
                {"value": "default", "resolvedModel": "claude-opus-5-9"},
                {"value": "opus", "resolvedModel": "claude-opus-5-9",
                 "supportedEffortLevels": ["low", "high"], "supportsFastMode": True},
            ]}}})
    elif asked["method"] == "initialize":
        say({"jsonrpc": "2.0", "id": asked["id"], "result": {
            "protocolVersion": 1, "agentCapabilities": {"promptCapabilities": {"image": True}},
            "agentInfo": {"name": "@agentclientprotocol/claude-agent-acp", "version": os.environ["NESSA_STAND_IN_VERSION"]}}})
    else:
        assert asked["method"] == "session/new", asked
        say({"jsonrpc": "2.0", "id": asked["id"], "result": {"sessionId": "s", "configOptions": [
            {"id": "model", "category": "model", "type": "select", "currentValue": "default",
             "options": [{"value": "default", "name": "Default"},
                         {"value": "opus", "name": "Opus 5.9"}]}]}})
"#;

async fn stand_in(native: &str) -> ModelChoices {
    let (workspace, mut config, _) = test_acp_configuration("discovery", 32);
    let program = workspace.path().join("claude-stand-in");
    std::fs::write(&program, STAND_IN).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700)).unwrap();
    config.executable = ExecutableUseSnapshot::unmanaged(program.clone());
    config.arguments.clear();
    config
        .environment
        .insert("NESSA_STAND_IN_NATIVE".into(), native.into());
    config.environment.insert(
        "NESSA_STAND_IN_VERSION".into(),
        nessa_agent_launch::vendors::claude::adapter()
            .version
            .as_str()
            .into(),
    );
    config
        .runtime_environment
        .insert("PATH".into(), std::env::var_os("PATH").unwrap());
    LocalDiscovery {
        agent: AgentId::CLAUDE,
        config,
        cli: &ExecutableUseSnapshot::unmanaged(program),
        gate: &AdmitAll,
    }
    .probe()
    .await
    .unwrap()
}

#[tokio::test]
async fn spec_catalog_037_the_installed_claude_names_its_models() {
    let _process_slot = process_test_slot().await;
    let choices = stand_in("success").await;
    assert!(choices.is_lineup());
    assert_eq!(choices.current(), Some("claude-opus-5-9"));
    let [model] = choices.models() else {
        panic!("{choices:?}")
    };
    assert_eq!(model.model_id, "claude-opus-5-9");
    assert_eq!(model.display_name, "Claude Opus 5.9");
    assert!(model.fast_mode);
    assert_eq!(
        model.reasoning.as_ref().unwrap().effort_levels,
        ["low", "high"]
    );
}

#[tokio::test]
async fn spec_catalog_038_a_claude_that_does_not_answer_leaves_the_compiled_list() {
    let _process_slot = process_test_slot().await;
    for native in ["error", "exits"] {
        let choices = stand_in(native).await;
        assert!(choices.models().is_empty(), "{native}");
        assert!(!choices.is_lineup(), "{native}");
    }
}

#[tokio::test]
#[ignore = "requires NESSA_LIVE_CLAUDE_ACP and CLAUDE_CODE_EXECUTABLE; sends no prompt"]
async fn an_installed_claude_lists_its_models() {
    let _process_slot = process_test_slot().await;
    let (_workspace, config, _) = test_acp_configuration("live-discovery", 32);
    let mut config = live_config(
        config,
        "NESSA_LIVE_CLAUDE_ACP",
        &["HOME", "PATH", "CLAUDE_CONFIG_DIR"],
        &["ANTHROPIC_API_KEY", "CLAUDE_CODE_OAUTH_TOKEN"],
    );
    let cli = std::env::var_os("CLAUDE_CODE_EXECUTABLE").unwrap();
    config
        .runtime_environment
        .insert("CLAUDE_CODE_EXECUTABLE".into(), cli.clone());
    let choices = LocalDiscovery {
        agent: AgentId::CLAUDE,
        config,
        cli: &ExecutableUseSnapshot::unmanaged(cli.into()),
        gate: &AdmitAll,
    }
    .probe()
    .await
    .unwrap();
    for model in choices.models() {
        println!(
            "{} | {} | {:?} | fast {}",
            model.model_id, model.display_name, model.reasoning, model.fast_mode
        );
    }
    println!("opens on {:?}", choices.current());
    assert!(choices.is_lineup());
}
