//! The name an agent is known by outside the server.

use super::*;

#[test]
fn the_agents_are_the_descriptor_list_in_its_order() {
    let named: Vec<&str> = AgentId::ALL.iter().map(|agent| agent.name()).collect();
    let listed: Vec<&str> = crate::agents::all()
        .iter()
        .map(|agent| agent.name)
        .collect();
    assert_eq!(named, listed);
}

#[test]
fn every_agent_has_a_name_that_resolves_back_to_it() {
    for agent in AgentId::ALL {
        assert_eq!(AgentId::parse(agent.name()), Some(*agent), "{agent:?}");
    }
}

#[test]
fn no_two_agents_answer_to_the_same_name() {
    // A conversation record, a configuration and the wire all name agents with
    // these strings, so a collision would silently run one agent's stored work
    // on another.
    let mut names: Vec<&str> = AgentId::ALL.iter().map(|agent| agent.name()).collect();
    names.sort_unstable();
    let total = names.len();
    names.dedup();
    assert_eq!(names.len(), total, "two agents share a name");
}

/// The agents this build can drive, named rather than derived from the listing
/// itself.
///
/// An agent missing from here is one setup stops offering and one a stored
/// conversation can no longer be resumed on, and both of those are too quiet a
/// change to make by editing a single constant — the server would simply go on
/// working, about fewer agents.
#[test]
fn nessa_drives_claude_codex_opencode_kiro_and_antigravity() {
    assert_eq!(
        AgentId::ALL
            .iter()
            .map(|agent| agent.name())
            .collect::<Vec<_>>(),
        ["claude", "codex", "opencode", "kiro", "antigravity"]
    );
}

/// Whether an agent needs an account is a fact about the agent, so it is the
/// same on every host and every agent has to say which it is.
#[test]
fn every_configured_agent_requires_its_supported_account_evidence() {
    for agent in AgentId::ALL {
        assert!(agent.needs_sign_in(), "{agent:?}");
    }
}

#[test]
fn an_unknown_name_is_never_resolved_to_some_other_agent() {
    for name in ["", "Claude", "codex-acp", "gpt", " codex"] {
        assert_eq!(AgentId::parse(name), None, "{name:?}");
    }
}

#[path = "../../../../verification/agents/golden.rs"]
mod golden;

/// AGENT-003 (e): every agent keeps the name and provider name stored records
/// and the wire already carry, in listing order.
#[test]
fn spec_agent_003_golden_unchanged_agent_names() {
    let agents: Vec<serde_json::Value> = AgentId::ALL
        .iter()
        .map(|agent| {
            serde_json::json!({
                "name": agent.name(),
                "providerName": agent.provider_name(),
                "needsSignIn": agent.needs_sign_in(),
            })
        })
        .collect();
    golden::assert_golden("agent-names.json", &serde_json::Value::Array(agents));
}
