use std::collections::BTreeSet;

use nessa_types::agents::{self, AgentDescriptor, Credential};
use serde_json::{json, Value};

fn schema() -> Value {
    nessa_product_values::schema::assemble_schema(&[
        (
            "machines",
            include_str!("../../../protocol/product/areas/machines/schema.json"),
        ),
        (
            "people",
            include_str!("../../../protocol/product/areas/people/schema.json"),
        ),
        (
            "sessions",
            include_str!("../../../protocol/product/areas/sessions/schema.json"),
        ),
    ])
}

fn definition(name: &str) -> Value {
    schema()["$defs"][name].clone()
}

fn strings(values: &Value) -> BTreeSet<String> {
    values
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_str().unwrap().to_owned())
        .collect()
}

fn keys(object: &Value) -> BTreeSet<String> {
    object.as_object().unwrap().keys().cloned().collect()
}

fn agents_where(fact: impl Fn(&AgentDescriptor) -> bool) -> BTreeSet<String> {
    agents::AgentRegistry::compiled()
        .listed()
        .map(|entry| entry.descriptor())
        .filter(|agent| fact(agent))
        .map(|agent| agent.name.to_owned())
        .collect()
}

#[test]
fn spec_agent_001_registries_match_descriptors_agent_lists_hold_every_agent() {
    for (definition_name, field) in [
        ("AgentsListResult", "items"),
        ("AgentsListRuntimesResult", "items"),
        ("AgentsListDetailsResult", "items"),
        ("AgentsListResult", "launchSources"),
        ("AgentsListResult", "runtimes"),
    ] {
        let most = definition(definition_name)["properties"][field]["maxItems"]
            .as_u64()
            .unwrap();
        assert!(
            most >= agents::AgentRegistry::MAX_AGENTS as u64,
            "{definition_name}.{field} holds at most {most}"
        );
    }
}

#[test]
fn spec_agent_001_registries_match_descriptors_native_hooks() {
    let hooks = agents_where(|agent| agent.native_hooks);
    assert_eq!(strings(&definition("NativeHooksAgent")["enum"]), hooks);
    let choices = definition("AgentsNativeHooks");
    assert_eq!(keys(&choices["properties"]), hooks);
    assert_eq!(strings(&choices["required"]), hooks);
}

#[test]
fn spec_agent_001_registries_match_descriptors_usage_limit_providers() {
    assert_eq!(
        strings(&definition("SessionUsageLimit")["properties"]["provider"]["enum"]),
        agents_where(|agent| agent.reports_usage_limits)
    );
}

#[test]
fn spec_agent_001_registries_match_descriptors_permission_sources() {
    assert_eq!(
        strings(&definition("PermissionRule")["properties"]["source"]["enum"]),
        agents_where(|agent| agent.asks_before_every_tool)
    );
}

#[test]
fn spec_agent_001_registries_match_descriptors_credential_accounts() {
    let accounts: Value = serde_json::from_str(include_str!(
        "../../../protocol/defaults/agent-credentials.json"
    ))
    .unwrap();
    assert_eq!(
        keys(&accounts["accounts"]),
        agents_where(|agent| matches!(agent.credential, Credential::Kept { .. }))
    );
}

#[test]
fn spec_agent_001_registries_match_descriptors_mcp_clients() {
    let clients: Value =
        serde_json::from_str(include_str!("../../../scripts/agents/mcp-clients.json")).unwrap();
    assert_eq!(keys(&clients["agents"]), agents_where(|_| true));
}

#[test]
fn spec_agent_001_registries_match_descriptors_negative_control() {
    let mut planted = agents_where(|agent| agent.native_hooks);
    planted.insert("planted".to_owned());
    assert_ne!(strings(&definition("NativeHooksAgent")["enum"]), planted);
}

#[test]
fn spec_agent_001_registries_match_descriptors_profile_agents() {
    let running = agents_where(|agent| agent.runs_team_profiles());
    for definition_name in ["AgentProfile", "AgentProfilesSaveParams"] {
        assert_eq!(
            strings(&definition(definition_name)["properties"]["agent"]["enum"]),
            running,
            "{definition_name}.agent"
        );
    }
}

#[test]
fn account_ids_on_the_wire_are_the_ids_the_registry_parses() {
    use nessa_types::agents::accounts::AgentAccountId;
    let id = definition("AgentAccountId");
    assert_eq!(id["pattern"], "^(default|acct_[a-z2-7]{10})$");
    let shortest = id["minLength"].as_u64().unwrap() as usize;
    let longest = id["maxLength"].as_u64().unwrap() as usize;
    for text in ["default", "acct_abcde23456"] {
        assert!(AgentAccountId::parse(text).is_ok());
        assert!((shortest..=longest).contains(&text.len()), "{text}");
    }
}

#[test]
fn account_states_on_the_wire_are_active_and_removing() {
    assert_eq!(
        strings(&definition("AgentAccountState")["enum"]),
        BTreeSet::from(["active".to_owned(), "removing".to_owned()])
    );
}

#[test]
fn spec_model_070_schema_rejects_invalid_switch_result() {
    let schema = json!({"$defs":{"ApprovalMode":definition("ApprovalMode"),"SessionsSetAgentResult":definition("SessionsSetAgentResult")},"$ref":"#/$defs/SessionsSetAgentResult"});
    let validator = jsonschema::validator_for(&schema).unwrap();
    for applied in [true, false] {
        let mut receipt = json!({"requestId":"switch","applied":applied});
        assert_eq!(validator.is_valid(&receipt), !applied);
        receipt["approvalMode"] = json!("ask");
        assert_eq!(validator.is_valid(&receipt), applied);
    }
}
