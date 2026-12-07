//! `agents.describe`: every agent's descriptor facts, built from
//! `nessa_types::agents::all()` and from nothing else, so a client never keeps
//! its own list of agents.

use nessa_protocol::product::generated::{
    AgentAccountKind, AgentDescription, AgentsDescribeResult,
};
use nessa_types::agents::{self, AccountKind, AgentDescriptor, Credential};

/// The answer, in descriptor order.
pub(crate) fn describe() -> AgentsDescribeResult {
    AgentsDescribeResult {
        agents: agents::all()
            .iter()
            .map(|agent| description(agent))
            .collect(),
    }
}

fn description(agent: &AgentDescriptor) -> AgentDescription {
    AgentDescription {
        name: agent.name.into(),
        display_name: agent.display_name.into(),
        needs_sign_in: agent.needs_sign_in,
        account_kinds: agent
            .account_kinds
            .iter()
            .map(|kind| account_kind(*kind))
            .collect(),
        credential: match agent.credential {
            Credential::Native => "native",
            Credential::Kept { .. } => "kept",
        }
        .into(),
        native_hooks: agent.native_hooks,
        has_mock: agent.mock_command.is_some(),
        terminal_sign_in: agent.terminal_sign_in.into(),
        usage_limits: agent.reports_usage_limits,
        offered_at_setup: agent.offered_at_setup,
        catalog_provider: agent.catalog_provider.into(),
        asks_before_every_tool: agent.asks_before_every_tool,
    }
}

fn account_kind(kind: AccountKind) -> AgentAccountKind {
    match kind {
        AccountKind::Default => AgentAccountKind::Default,
        AccountKind::Folder => AgentAccountKind::Folder,
        AccountKind::ApiKey => AgentAccountKind::ApiKey,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn spec_agent_001_registries_match_descriptors_client_fixture() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("../../../../src/test/agents-described.json"))
                .unwrap();
        assert_eq!(serde_json::to_value(super::describe()).unwrap(), fixture);
    }
}
