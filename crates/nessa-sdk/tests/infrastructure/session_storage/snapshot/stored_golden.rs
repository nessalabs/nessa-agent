//! AGENT-003 (e): a saved usage limit keeps the provider spelling records
//! already on disk carry.
use super::SavedUsageLimitProvider;
use crate::application::agent_execution::agents::UsageLimitProvider;
use serde_json::{Map, Value};

use crate::golden;

#[test]
fn spec_agent_003_golden_unchanged_saved_usage_limit_provider() {
    let mut spellings = Map::new();
    for (agent, provider) in [
        (
            "claude",
            UsageLimitProvider::of(nessa_types::agents::AgentId::CLAUDE),
        ),
        (
            "codex",
            UsageLimitProvider::of(nessa_types::agents::AgentId::CODEX),
        ),
    ] {
        let saved = serde_json::to_value(SavedUsageLimitProvider::from(provider)).unwrap();
        let back: SavedUsageLimitProvider = serde_json::from_value(saved.clone()).unwrap();
        assert_eq!(UsageLimitProvider::from(back), provider);
        spellings.insert(agent.to_owned(), saved);
    }
    golden::assert_golden("saved-usage-limit-provider.json", &Value::Object(spellings));
}

#[test]
fn spec_agent_034_a_limit_of_an_agent_with_no_driver_round_trips_by_name() {
    let agent = nessa_types::agents::AgentId::parse("retired-agent").unwrap();
    let provider = UsageLimitProvider::of(agent);
    let saved = serde_json::to_value(SavedUsageLimitProvider::from(provider)).unwrap();
    assert_eq!(saved, serde_json::json!("retired-agent"));
    let back: SavedUsageLimitProvider = serde_json::from_value(saved).unwrap();
    assert_eq!(UsageLimitProvider::from(back), provider);
}

#[test]
fn spec_agent_021_antigravity_limit_plan_row_the_plan_is_saved_with_the_limit() {
    use super::SavedAccountPlan;
    use crate::application::agent_execution::agents::AccountPlan;
    let plan = AccountPlan::new(
        "Google AI Pro",
        Some("https://antigravity.google/g1-upgrade"),
    )
    .unwrap();
    let saved = serde_json::to_value(SavedAccountPlan::from(&plan)).unwrap();
    assert_eq!(
        saved,
        serde_json::json!({"name": "Google AI Pro", "upgrade_url": "https://antigravity.google/g1-upgrade"})
    );
    let back: SavedAccountPlan = serde_json::from_value(saved).unwrap();
    assert_eq!(back.restore().unwrap(), plan);
    let refused_link: SavedAccountPlan = serde_json::from_value(
        serde_json::json!({"name": "Google AI Pro", "upgrade_url": "http://example.com"}),
    )
    .unwrap();
    let restored = refused_link.restore().unwrap();
    assert_eq!(restored.name(), "Google AI Pro");
    assert_eq!(restored.upgrade_url(), None);
}

#[test]
fn spec_agent_031_a_saved_agent_unavailable_reads_back_as_itself() {
    use crate::application::agent_execution::agents::AgentError;
    let saved =
        serde_json::to_value(super::SavedError::from(AgentError::AgentUnavailable)).unwrap();
    assert_eq!(saved, serde_json::json!("AgentUnavailable"));
    let back: super::SavedError = serde_json::from_value(saved).unwrap();
    assert!(matches!(
        AgentError::try_from(back),
        Ok(AgentError::AgentUnavailable)
    ));
}

#[test]
fn spec_agent_031_a_saved_attachment_refused_as_not_offered_reads_back_as_itself() {
    use crate::application::agent_execution::agents::{AttachmentFailureCode, AttachmentPhase};
    let phase = AttachmentPhase::Failed(AttachmentFailureCode::AgentUnavailable);
    let saved = serde_json::to_value(super::AttachmentState::from(phase)).unwrap();
    assert_eq!(saved, serde_json::json!({ "Failed": "AgentUnavailable" }));
    let back: super::AttachmentState = serde_json::from_value(saved).unwrap();
    assert_eq!(AttachmentPhase::from(back), phase);
}
