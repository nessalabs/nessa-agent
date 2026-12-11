use nessa_protocol::product::generated::{
    AgentAccountKind, AgentDescription, AgentLaunch, AgentsDescribeResult,
};
use nessa_types::agents::{AccountKind, Credential, RegistryEntry};

/// The answer, in descriptor order.
pub(crate) fn describe(
    catalog: &crate::agents::application::GatewayCatalog,
) -> AgentsDescribeResult {
    let snapshot = catalog.current();
    let wire = catalog.wire_of(&snapshot);
    AgentsDescribeResult {
        snapshot_id: wire.snapshot_id,
        gateway_epoch: wire.gateway_epoch,
        agents: snapshot
            .agents()
            .listed()
            .chain(snapshot.agents().offered())
            .map(description)
            .collect(),
    }
}

fn description(entry: &RegistryEntry) -> AgentDescription {
    let agent = entry.descriptor();
    AgentDescription {
        kind: entry.kind().as_str().into(),
        enabled: entry
            .standard()
            .is_none_or(|facts| facts.enabled().is_some()),
        launch: entry.standard().map(|facts| AgentLaunch {
            program: facts.entry().program.clone(),
            arguments: facts.entry().arguments.clone(),
            launch_digest: facts.entry().launch_digest.clone(),
        }),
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
        own_sign_in: agent
            .launch
            .api_key
            .as_ref()
            .is_some_and(|launch| launch.own_sign_in),
        terminal_sign_in: agent.terminal_sign_in.into(),
        usage_limits: agent.reports_usage_limits,
        offered_at_setup: agent.offered_at_setup,
        catalog_provider: agent.catalog_provider.into(),
        model_maker: agent.model_maker.into(),
        asks_before_every_tool: agent.asks_before_every_tool,
        mark: agent.mark.into(),
        figure: agent.figure.map(Into::into),
        sign_in_art: agent.sign_in_art.into(),
        key_hint: agent.key_hint.map(Into::into),
        terminal_apps: agent
            .terminal_apps
            .iter()
            .map(|app| (*app).into())
            .collect(),
        composer_default_model: agent.composer_default_model.map(Into::into),
        bundled_entry: agent
            .launch
            .bundled
            .as_ref()
            .map(|bundled| bundled.entry.into()),
        folder_variable: agent
            .account_kinds
            .contains(&AccountKind::Folder)
            .then(|| agent.launch.inherited_environment.first())
            .flatten()
            .map(|variable| (*variable).into()),
        bundled_model: agent
            .launch
            .bundled
            .as_ref()
            .map(|bundled| bundled.default_model.into()),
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
    use nessa_types::agents::{AgentId, AgentRegistry};

    #[test]
    fn spec_agent_030_one_snapshot() {
        let catalog = std::sync::Arc::new(
            nessa_catalog::infrastructure::baseline_listing(
                AgentRegistry::of_compiled(&[AgentId::CODEX, AgentId::CLAUDE]).unwrap(),
            )
            .unwrap(),
        );
        let gateway = crate::agents::application::GatewayCatalog::start(catalog.clone());
        let described = super::describe(&gateway);
        let snapshot = gateway.current();
        assert_eq!(
            described.snapshot_id,
            gateway.wire_of(&snapshot).snapshot_id
        );
        let names: Vec<(&str, &str)> = described
            .agents
            .iter()
            .map(|agent| (agent.name.as_str(), agent.kind.as_str()))
            .collect();
        assert_eq!(names, [("claude", "compiled"), ("codex", "compiled")]);
    }

    fn described_back() -> serde_json::Value {
        let mut described = super::describe(&Default::default());
        described.gateway_epoch = "0123456789abcdef0123456789abcdef".to_owned();
        let text = serde_json::to_string(&described).unwrap();
        serde_json::from_str(&nessa_types::agents::vendors::named_back(&text)).unwrap()
    }

    #[cfg(not(feature = "fixture-agent"))]
    #[test]
    fn spec_agent_001_registries_match_descriptors_client_fixture() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../protocol/defaults/agents-described.json"
        ))
        .unwrap();
        assert_eq!(described_back(), fixture);
    }

    #[cfg(feature = "fixture-agent")]
    fn fixture() -> nessa_protocol::product::generated::AgentDescription {
        super::describe(&Default::default())
            .agents
            .into_iter()
            .find(|agent| agent.name == nessa_types::agents::AgentId::FIXTURE.name())
            .expect("agents.describe lists the fixture agent")
    }

    #[cfg(feature = "fixture-agent")]
    #[test]
    fn spec_agent_002_fixture_agent_listed() {
        let descriptor = nessa_types::agents::vendors::fixture::DESCRIPTOR;
        let described = fixture();
        assert_eq!(described.display_name, descriptor.display_name);
        assert_eq!(described.catalog_provider, descriptor.catalog_provider);
        assert_eq!(
            described.bundled_entry.as_deref(),
            descriptor
                .launch
                .bundled
                .as_ref()
                .map(|bundled| bundled.entry)
        );
        assert_eq!(
            described.folder_variable.as_deref(),
            descriptor.launch.inherited_environment.first().copied()
        );
    }

    #[cfg(feature = "fixture-agent")]
    #[test]
    fn spec_agent_002_fixture_sign_in_command() {
        let descriptor = nessa_types::agents::vendors::fixture::DESCRIPTOR;
        assert_eq!(fixture().terminal_sign_in, descriptor.terminal_sign_in);
        assert!(nessa_types::agents::vendors::ids()
            .filter(|agent| *agent != nessa_types::agents::AgentId::FIXTURE)
            .all(|agent| {
                nessa_types::agents::vendors::compiled(agent)
                    .expect("compiled")
                    .terminal_sign_in
                    != descriptor.terminal_sign_in
            }));
    }

    #[cfg(feature = "fixture-agent")]
    #[test]
    fn spec_agent_002_fixture_agent_described_to_clients() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../protocol/defaults/agents-described-fixture.json"
        ))
        .unwrap();
        assert_eq!(described_back(), fixture);
    }
}
