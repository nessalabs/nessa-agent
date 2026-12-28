//! Antigravity's settings through the shared binding: the presets it lists
//! and the thinking levels its models offer reach a provider, and what it does
//! not offer is refused there.
use super::support::*;
use crate::vendors::{bind as bind_agent, BindingRequest};
use nessa_agent_domain::model_metadata::entities::ModelMetadata;
use nessa_agent_domain::model_metadata::value_objects::EffortLevel;
use nessa_agent_ports::agent_execution::providers::NativeHooksSwitch;
use nessa_agent_ports::model_metadata_json::load_catalog;
use std::{fs::File, path::PathBuf};

fn gemini(model_id: &str) -> ModelMetadata {
    let catalog = load_catalog(
        File::open(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/models.json"))
            .unwrap(),
        std::sync::Arc::new(nessa_types::agents::AgentRegistry::compiled()),
    )
    .unwrap();
    ModelMetadataDto::into_metadata(
        catalog.select("gemini", model_id).unwrap(),
        &nessa_types::agents::AgentRegistry::compiled(),
    )
    .unwrap()
}

fn request(mode: ApprovalMode) -> (tempfile::TempDir, BindingRequest) {
    let (root, config, _) = test_acp_configuration("echo", 16);
    let state_directory = root.path().join("antigravity");
    (
        root,
        BindingRequest {
            config,
            model: gemini("gemini-4-neon"),
            limits: TokenLimits::new(900, 100).unwrap(),
            audit: Arc::new(RecordingAudit::default()),
            prompt: None,
            approval_mode: mode,
            effort: None,
            native_hooks: NativeHooksSwitch::off(),
            state_directory,
            sign_in_folder: None,
            admission: None,
            standard: None,
        },
    )
}

fn bind(mode: ApprovalMode) -> Result<BoundProgram, AgentError> {
    let (_root, request) = request(mode);
    bind_agent(nessa_types::agents::AgentId::ANTIGRAVITY, request)
}

#[test]
fn spec_agent_020_antigravity_model_and_thinking_auto_binds_and_full_is_refused() {
    let bound = bind(ApprovalMode::Auto).unwrap();
    assert_eq!(bound.provider.approval_mode(), Some(ApprovalMode::Auto));
    assert!(bind(ApprovalMode::Full).is_err());
}

#[test]
fn spec_agent_020_antigravity_model_and_thinking_a_thinking_level_survives_normalization() {
    let bound = bind(ApprovalMode::Ask).unwrap();
    let xhigh = EffortLevel::new("xhigh".into()).unwrap();
    let changed = bound
        .provider
        .with_model_configuration(Some(ApprovalMode::Auto), Some(xhigh.clone()), None)
        .unwrap();
    assert_eq!(changed.effort_level(), Some(xhigh));
    assert_eq!(changed.approval_mode(), Some(ApprovalMode::Auto));
    let unknown = EffortLevel::new("max".into()).unwrap();
    assert!(bound
        .provider
        .with_model_configuration(Some(ApprovalMode::Ask), Some(unknown), None)
        .is_err());
}
