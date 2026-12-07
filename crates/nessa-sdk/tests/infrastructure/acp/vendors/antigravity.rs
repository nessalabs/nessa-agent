use super::*;
use crate::application::dto::ModelMetadataDto;

fn recorded() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../../verification/agents/recordings/antigravity-1.5.25.json"
    ))
    .unwrap()
}

fn catalog_model(model_id: &str) -> ModelMetadata {
    let catalog: Value =
        serde_json::from_str(include_str!("../../../../data/models.json")).unwrap();
    let entry = catalog["models"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["modelId"] == model_id)
        .unwrap()
        .clone();
    ModelMetadata::try_from(serde_json::from_value::<ModelMetadataDto>(entry).unwrap()).unwrap()
}

fn capabilities(model_id: &str) -> EffectiveCapabilities {
    let model = catalog_model(model_id);
    Antigravity::capabilities(&model, model.limits(), true, true).unwrap()
}

fn profile(mode: ApprovalMode, effort: Option<&str>) -> AntigravityProfile {
    AntigravityProfile {
        model: "gemini-4-neon".into(),
        approval_mode: mode,
        effort_level: effort.map(|level| EffortLevel::new(level.into()).unwrap()),
    }
}

fn applied(session: &Value, requests: &[Value]) -> Value {
    let mut result = session.clone();
    for request in requests {
        let id = request["configId"].as_str().unwrap();
        for option in result["configOptions"].as_array_mut().unwrap() {
            if option["id"] == id {
                option["currentValue"] = request["value"].clone();
            }
        }
    }
    result
}

#[test]
fn spec_agent_020_antigravity_conversation_accepts_the_recorded_harness() {
    let frames = recorded()["frames"].clone();
    let profile = profile(ApprovalMode::Ask, None);
    profile.validate_initialize(&frames["initialize"]).unwrap();
    let mut other = frames["initialize"].clone();
    other["agentInfo"]["version"] = "1.5.26".into();
    assert!(profile.validate_initialize(&other).is_err());
}

#[test]
fn spec_agent_020_antigravity_model_and_thinking_selected_and_read_back() {
    let session = recorded()["frames"]["sessionNew"].clone();
    let capabilities = capabilities("gemini-4-neon");
    let profile = profile(ApprovalMode::Auto, Some("xhigh"));
    profile
        .verify_session(&session, &capabilities, false)
        .unwrap();
    let requests = profile.session_configuration("<session-1>");
    let ids: Vec<&str> = requests
        .iter()
        .map(|request| request["configId"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["model", "thought_level", "mode"]);
    assert_eq!(requests[1]["value"], "xhigh");
    assert_eq!(requests[2]["value"], "auto");
    profile
        .verify_session(&applied(&session, &requests), &capabilities, true)
        .unwrap();
    assert!(profile
        .verify_session(&applied(&session, &requests[..2]), &capabilities, true)
        .is_err());
}

#[test]
fn spec_agent_020_antigravity_model_and_thinking_refuses_a_model_it_does_not_offer() {
    let session = recorded()["frames"]["sessionNew"].clone();
    let mut profile = profile(ApprovalMode::Ask, None);
    profile.model = "gemini-9-unknown".into();
    assert!(profile
        .verify_session(&session, &capabilities("gemini-4-neon"), false)
        .is_err());
}

#[test]
fn spec_agent_020_antigravity_signed_out_is_a_sign_in_error() {
    let signed_out = recorded()["frames"]["signedOut"]["code"].as_i64().unwrap();
    assert!(Antigravity.sign_in_error(signed_out, None));
    assert!(!Antigravity.sign_in_error(-32603, None));
}

#[test]
fn only_gemini_catalog_models_bind() {
    let other = catalog_model("gpt-6-astra");
    assert!(Antigravity::capabilities(&other, other.limits(), true, true).is_err());
    let gemini = catalog_model("gemini-4-carbon");
    assert!(Antigravity::capabilities(&gemini, gemini.limits(), false, true).is_err());
}
