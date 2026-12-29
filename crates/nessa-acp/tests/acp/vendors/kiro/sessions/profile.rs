use super::*;
use nessa_agent_domain::common::value_objects::TokenLimits;
use nessa_agent_domain::effective_capabilities::value_objects::BindingRestrictions;
use nessa_agent_domain::model_metadata::value_objects::{Modalities, ModelFeatures};
use nessa_agent_ports::dto::{ModalitiesDto, ModelMetadataDto};

fn capabilities(agent: &str) -> EffectiveCapabilities {
    let text = ModalitiesDto {
        text: true,
        image: false,
        audio: false,
    };
    let model = ModelMetadataDto::into_metadata(
        ModelMetadataDto {
            provider: "kiro".into(),
            model_id: agent.into(),
            display_name: "Kiro".into(),
            input: text,
            image_input: None,
            output: text,
            tool_use: true,
            reasoning: None,
            fast_mode: false,
            max_context_window_tokens: 1000,
            max_output_tokens: 100,
            knowledge_cutoff: "2025-01".into(),
            documentation_url: "https://kiro.dev/docs/cli/".into(),
            provider_ids: Vec::new(),
        },
        &nessa_types::agents::AgentRegistry::compiled(),
    )
    .unwrap();
    let text = Modalities::new(true, false, false).unwrap();
    EffectiveCapabilities::new(
        &model,
        BindingRestrictions::new(
            ModelFeatures::new(text, text, true, false, false),
            model.limits(),
        ),
        TokenLimits::new(1000, 100).unwrap(),
    )
    .unwrap()
}

fn opened(current: &str, offered: &[&str]) -> Value {
    json!({
        "sessionId": "kiro-session",
        "modes": {
            "currentModeId": current,
            "availableModes": offered
                .iter()
                .map(|id| json!({"id": id, "name": id, "description": ""}))
                .collect::<Vec<_>>(),
        },
    })
}

const BUILT_IN: [&str; 3] = ["kiro_default", "kiro_planner", "kiro_guide"];

#[test]
fn only_the_kiro_engine_is_accepted_and_its_version_is_the_admissions() {
    let profile = KiroProfile::new("kiro_default", ApprovalMode::Ask);
    assert_eq!(profile.started_program(), Some("kiro"));
    let engine = json!({"agentInfo": {"name": HARNESS, "version": "3.7.0"}});
    assert!(profile.validate_initialize(&engine).is_ok());
    for other in [
        json!({"agentInfo": {"name": "Kiro", "version": "3.8.0"}}),
        json!({}),
    ] {
        assert!(profile.validate_initialize(&other).is_err(), "{other}");
    }
}

#[test]
fn every_session_selects_the_recorded_agent_with_set_mode() {
    let profile = KiroProfile::new("kiro_planner", ApprovalMode::Ask);
    assert_eq!(profile.configuration_method(), "session/set_mode");
    assert_eq!(
        profile.session_configuration("kiro-session"),
        vec![json!({"sessionId": "kiro-session", "modeId": "kiro_planner"})]
    );
}

#[test]
fn a_session_without_the_recorded_agent_is_refused_not_substituted() {
    let profile = KiroProfile::new("kiro_planner", ApprovalMode::Ask);
    let refused = profile.verify_session(
        &opened("kiro_default", &["kiro_default", "kiro_guide"]),
        &capabilities("kiro_planner"),
        false,
    );
    assert!(
        matches!(refused, Err(AgentError::Configuration(_))),
        "{refused:?}"
    );
}

#[test]
fn kiro_starting_in_its_default_agent_is_fine_until_the_selection_lands() {
    let profile = KiroProfile::new("kiro_planner", ApprovalMode::Ask);
    let started = opened("kiro_default", &BUILT_IN);
    assert!(profile
        .verify_session(&started, &capabilities("kiro_planner"), false)
        .is_ok());
    assert!(profile
        .verify_session(&started, &capabilities("kiro_planner"), true)
        .is_err());
    assert!(profile
        .verify_session(
            &opened("kiro_planner", &BUILT_IN),
            &capabilities("kiro_planner"),
            true
        )
        .is_ok());
}

#[test]
fn a_configured_session_moving_to_another_agent_fails() {
    let profile = KiroProfile::new("kiro_planner", ApprovalMode::Ask);
    let capabilities = capabilities("kiro_planner");
    let moved = json!({"sessionUpdate": "current_mode_update", "currentModeId": "kiro_default"});
    let stayed = json!({"sessionUpdate": "current_mode_update", "currentModeId": "kiro_planner"});
    assert!(profile
        .verify_update("current_mode_update", &moved, &capabilities, false)
        .is_ok());
    assert!(profile
        .verify_update("current_mode_update", &moved, &capabilities, true)
        .is_err());
    assert!(profile
        .verify_update("current_mode_update", &stayed, &capabilities, true)
        .is_ok());
}

#[test]
fn changing_the_model_moves_the_session_to_that_agent() {
    let mut profile = KiroProfile::new("kiro_default", ApprovalMode::Ask);
    let selection = profile
        .change_model("kiro-session", &capabilities("kiro_guide"), None)
        .unwrap();
    assert_eq!(
        selection,
        json!({"sessionId": "kiro-session", "modeId": "kiro_guide"})
    );
    let (mode, effort, timing) = profile
        .confirm_model(&json!({}), &capabilities("kiro_guide"))
        .unwrap();
    assert_eq!(mode, ApprovalMode::Ask);
    assert_eq!(effort, None);
    assert_eq!(timing, ModelChangeTiming::NextTurn);
    let moved = json!({"sessionUpdate": "current_mode_update", "currentModeId": "kiro_default"});
    assert!(profile
        .verify_update(
            "current_mode_update",
            &moved,
            &capabilities("kiro_guide"),
            true
        )
        .is_err());
}

#[test]
fn full_is_the_hosts_and_sends_kiro_nothing() {
    let mut profile = KiroProfile::new("kiro_default", ApprovalMode::Ask);
    let capabilities = capabilities("kiro_guide");
    assert_eq!(profile.host_preset(), Some(ApprovalMode::Ask));
    assert_eq!(
        profile
            .change_approval_mode("kiro-session", ApprovalMode::Full)
            .unwrap(),
        None
    );
    assert_eq!(profile.host_preset(), Some(ApprovalMode::Full));
    profile
        .change_model("kiro-session", &capabilities, None)
        .unwrap();
    let (mode, _, _) = profile.confirm_model(&json!({}), &capabilities).unwrap();
    assert_eq!(mode, ApprovalMode::Full);
    assert!(profile.verified_approval_mode(&capabilities, mode));
    profile
        .change_approval_mode("kiro-session", ApprovalMode::Ask)
        .unwrap();
    assert_eq!(profile.host_preset(), Some(ApprovalMode::Ask));
}

#[test]
fn auto_is_never_retained() {
    let mut profile = KiroProfile::new("kiro_default", ApprovalMode::Ask);
    let capabilities = capabilities("kiro_default");
    assert!(!profile.verified_approval_mode(&capabilities, ApprovalMode::Auto));
    assert!(profile
        .retain_model_configuration(&capabilities, None, ApprovalMode::Auto, None)
        .is_err());
    assert!(profile
        .change_approval_mode("kiro-session", ApprovalMode::Auto)
        .is_err());
}

fn mode_update(agent: &str) -> Value {
    json!({"sessionUpdate": "current_mode_update", "currentModeId": agent})
}

#[test]
fn a_report_of_another_agent_before_the_acknowledgement_refuses_the_session() {
    let caps = capabilities("kiro_planner");
    let mut profile = KiroProfile::new("kiro_planner", ApprovalMode::Ask);
    profile.selection_sent();
    profile
        .observe_update(
            "current_mode_update",
            &mode_update("kiro_guide"),
            &caps,
            false,
        )
        .unwrap();
    assert!(profile.verify_session(&json!({}), &caps, true).is_err());
}

#[test]
fn a_report_of_the_selected_agent_or_none_settles_the_session() {
    let caps = capabilities("kiro_planner");
    let mut profile = KiroProfile::new("kiro_planner", ApprovalMode::Ask);
    profile.selection_sent();
    assert!(profile.verify_session(&json!({}), &caps, true).is_ok());
    profile
        .observe_update(
            "current_mode_update",
            &mode_update("kiro_planner"),
            &caps,
            false,
        )
        .unwrap();
    assert!(profile.verify_session(&json!({}), &caps, true).is_ok());
}

#[test]
fn a_report_from_before_the_selection_does_not_describe_its_answer() {
    let caps = capabilities("kiro_planner");
    let mut profile = KiroProfile::new("kiro_planner", ApprovalMode::Ask);
    profile
        .observe_update(
            "current_mode_update",
            &mode_update("kiro_default"),
            &caps,
            false,
        )
        .unwrap();
    profile.selection_sent();
    assert!(profile.verify_session(&json!({}), &caps, true).is_ok());
}

#[test]
fn a_mid_chat_change_kiro_reported_elsewhere_is_not_confirmed() {
    let planner = capabilities("kiro_planner");
    let guide = capabilities("kiro_guide");
    let mut profile = KiroProfile::new("kiro_planner", ApprovalMode::Ask);
    profile.change_model("kiro-session", &guide, None).unwrap();
    profile
        .observe_update(
            "current_mode_update",
            &mode_update("kiro_default"),
            &guide,
            false,
        )
        .unwrap();
    assert!(profile.confirm_model(&json!({}), &guide).is_err());
    let mut profile = KiroProfile::new("kiro_planner", ApprovalMode::Ask);
    profile
        .observe_update(
            "current_mode_update",
            &mode_update("kiro_planner"),
            &planner,
            true,
        )
        .unwrap();
    profile.change_model("kiro-session", &guide, None).unwrap();
    assert!(profile.confirm_model(&json!({}), &guide).is_ok());
}
