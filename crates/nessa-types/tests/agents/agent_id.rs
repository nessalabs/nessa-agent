use super::*;
use crate::agents::{vendors, AgentRegistry};

#[test]
fn every_compiled_agent_has_a_name_that_resolves_back_to_it() {
    for agent in vendors::ids() {
        assert_eq!(AgentId::parse(agent.name()), Some(agent), "{agent:?}");
    }
}

#[test]
fn no_two_compiled_agents_answer_to_the_same_name() {
    let mut names: Vec<String> = vendors::ids()
        .map(|agent| agent.name().to_owned())
        .collect();
    names.sort_unstable();
    let total = names.len();
    names.dedup();
    assert_eq!(names.len(), total, "two agents share a name");
}

#[test]
fn nessa_drives_claude_codex_opencode_kiro_and_antigravity() {
    let names: Vec<String> = vendors::ids()
        .map(|agent| agent.name().to_owned())
        .collect();
    assert_eq!(
        names,
        ["claude", "codex", "opencode", "kiro", "antigravity"]
    );
}

#[test]
fn every_compiled_agent_requires_its_supported_account_evidence() {
    for agent in vendors::ids() {
        assert!(
            vendors::compiled(agent).expect("compiled").needs_sign_in,
            "{agent:?}"
        );
    }
}

#[test]
fn spec_agent_034_a_name_is_a_lowercase_slug_of_at_most_32_bytes() {
    for name in [
        "",
        "a",
        "Claude",
        "codex-acp ",
        " codex",
        "9agent",
        "-agent",
        "agent_x",
        "agent.x",
        "agent/x",
        "agent\u{e9}",
        "abcdefghijklmnopqrstuvwxyz0123456",
    ] {
        assert_eq!(AgentId::parse(name), None, "{name:?}");
    }
    for name in [
        "ab",
        "codex-acp",
        "retired-agent",
        "a1",
        "abcdefghijklmnopqrstuvwxyz012345",
    ] {
        let agent = AgentId::parse(name).expect(name);
        assert_eq!(agent.name(), name);
        assert_eq!(agent.to_string(), name);
    }
    assert_eq!(AgentId::MAX_BYTES, 32);
}

#[test]
fn spec_agent_034_a_slug_names_no_compiled_agent_until_one_is_built() {
    let retired = AgentId::parse("retired-agent").expect("slug");
    assert_eq!(vendors::compiled(retired), None);
    assert!(vendors::ids().all(|agent| agent != retired));
}

#[test]
fn agents_order_by_their_names() {
    let mut agents: Vec<AgentId> = ["kiro", "ab", "claude", "abc"]
        .into_iter()
        .map(|name| AgentId::parse(name).expect(name))
        .collect();
    agents.sort();
    let names: Vec<&str> = agents.iter().map(AgentId::name).collect();
    assert_eq!(names, ["ab", "abc", "claude", "kiro"]);
}

#[path = "../../../../verification/agents/golden.rs"]
mod golden;

#[test]
fn spec_agent_003_golden_unchanged_agent_names() {
    let agents: Vec<serde_json::Value> = AgentRegistry::compiled()
        .listed()
        .map(|entry| {
            serde_json::json!({
                "name": entry.id().name(),
                "providerName": entry.descriptor().provider_name,
                "needsSignIn": entry.descriptor().needs_sign_in,
            })
        })
        .collect();
    golden::assert_golden("agent-names.json", &serde_json::Value::Array(agents));
}
