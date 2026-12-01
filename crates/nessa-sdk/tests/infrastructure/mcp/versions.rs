//! Every pinned agent accepts the revision a Nessa MCP server answers its
//! `initialize` with, as recorded from the pinned binaries by
//! `scripts/agents/record-mcp-clients.mjs`.
use crate::infrastructure::mcp::{
    answered_protocol_version, NEWEST_INITIALIZE_VERSION, PROTOCOL_VERSIONS,
};
use serde_json::Value;

const RECORDING: &str = include_str!("../../../../../scripts/agents/mcp-clients.json");

fn accepts(recorded: &Value, version: &str) -> bool {
    match &recorded["accepts"] {
        Value::String(any) => any == "any",
        Value::Array(versions) => versions.iter().any(|accepted| accepted == version),
        _ => false,
    }
}

#[test]
fn every_pinned_agent_accepts_the_revision_its_initialize_is_answered_with() {
    let recording: Value = serde_json::from_str(RECORDING).unwrap();
    let agents = recording["agents"].as_object().unwrap();
    assert!(!agents.is_empty());
    for (agent, recorded) in agents {
        let asks = recorded["asks"].as_str().unwrap();
        let answered = answered_protocol_version(Some(asks));
        assert_eq!(
            answered, asks,
            "{agent} asks {asks}, which Nessa does not speak"
        );
        assert!(
            accepts(recorded, answered),
            "{agent} does not accept {answered}"
        );
        assert!(
            accepts(recorded, NEWEST_INITIALIZE_VERSION),
            "{agent} would not accept the fallback {NEWEST_INITIALIZE_VERSION}"
        );
    }
}

#[test]
fn a_revision_asked_and_spoken_is_echoed_and_any_other_gets_the_newest_initialize_one() {
    for version in PROTOCOL_VERSIONS {
        assert_eq!(answered_protocol_version(Some(version)), version);
    }
    for other in [None, Some(""), Some("2024-10-07"), Some("2099-01-01")] {
        assert_eq!(answered_protocol_version(other), NEWEST_INITIALIZE_VERSION);
    }
    assert!(PROTOCOL_VERSIONS.contains(&NEWEST_INITIALIZE_VERSION));
    assert!(NEWEST_INITIALIZE_VERSION < "2026-07-28");
}
