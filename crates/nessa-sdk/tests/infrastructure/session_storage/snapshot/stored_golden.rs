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
