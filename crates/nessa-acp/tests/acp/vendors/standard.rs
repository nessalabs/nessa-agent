use super::*;
use nessa_agent_engine::dto::ModelMetadataDto;
use nessa_types::agents::{AgentId, AgentRegistry, EnabledLaunch, StandardAcpEntry};

fn facts() -> Arc<StandardAcpFacts> {
    let entry = StandardAcpEntry {
        name: AgentId::parse("quokka").unwrap(),
        display_name: "Quokka".into(),
        program: "quokka".into(),
        arguments: vec!["acp".into()],
        harness: "Quokka ACP".into(),
        default_model: "quokka-one".into(),
        context_tokens: 200_000,
        output_tokens: 32_000,
        terminal_sign_in: "quokka sign-in".into(),
        offered_at_setup: false,
        mark: None,
        launch_digest: "digest".into(),
    };
    let enabled = EnabledLaunch {
        launch_digest: "digest".into(),
        model: "quokka-one".into(),
        context_tokens: 200_000,
        output_tokens: 32_000,
    };
    Arc::new(StandardAcpFacts::new(entry, Some(enabled)).unwrap())
}

fn model(provider: &str, facts: &Arc<StandardAcpFacts>) -> ModelMetadata {
    let registry = AgentRegistry::compiled()
        .with_standard(vec![(**facts).clone()])
        .unwrap();
    ModelMetadataDto::into_metadata(
        serde_json::from_value::<ModelMetadataDto>(json!({
            "provider": provider,
            "modelId": "quokka-one",
            "displayName": "Quokka One",
            "input": { "text": true, "image": false, "audio": false },
            "output": { "text": true, "image": false, "audio": false },
            "toolUse": true,
            "reasoning": null,
            "fastMode": false,
            "maxContextWindowTokens": 400000,
            "maxOutputTokens": 32000,
            "knowledgeCutoff": "2026-01",
            "documentationUrl": "https://example.invalid/quokka-one"
        }))
        .unwrap(),
        &registry,
    )
    .unwrap()
}

#[test]
fn spec_agent_036_a_catalog_agent_asks_and_runs_only_its_own_models() {
    let facts = facts();
    assert_eq!(
        Standard::approval_modes("quokka-one")
            .iter()
            .map(|mode| mode.id)
            .collect::<Vec<_>>(),
        [ApprovalMode::Ask]
    );
    let own = model("quokka", &facts);
    let limits = TokenLimits::new(200_000, 32_000).unwrap();
    assert!(Standard::capabilities(&facts, &own, limits, true, false).is_ok());
    let other = model("anthropic", &facts);
    assert!(Standard::capabilities(&facts, &other, limits, true, false).is_err());
}

#[test]
fn spec_agent_036_the_harness_must_be_the_one_the_entry_names() {
    let profile = StandardProfile { facts: facts() };
    assert!(profile
        .validate_initialize(&json!({ "agentInfo": { "name": "Quokka ACP", "version": "1.0.0" } }))
        .is_ok());
    assert!(profile
        .validate_initialize(&json!({ "agentInfo": { "name": "Other ACP", "version": "1.0.0" } }))
        .is_err());
    assert!(profile.validate_initialize(&json!({})).is_err());
    assert!(profile.verified_approval_mode(
        &Standard::capabilities(
            &profile.facts,
            &model("quokka", &profile.facts),
            TokenLimits::new(200_000, 32_000).unwrap(),
            true,
            false
        )
        .unwrap(),
        ApprovalMode::Ask
    ));
}
