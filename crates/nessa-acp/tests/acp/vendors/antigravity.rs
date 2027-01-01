use super::*;
use nessa_agent_ports::dto::ModelMetadataDto;

fn recorded() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../verification/agents/recordings/antigravity-1.5.25.json"
    ))
    .unwrap()
}

fn catalog_model(model_id: &str) -> ModelMetadata {
    let catalog: Value =
        serde_json::from_str(include_str!("../../../../../catalog/models.json")).unwrap();
    let entry = catalog["models"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["modelId"] == model_id)
        .unwrap()
        .clone();
    ModelMetadataDto::into_metadata(
        serde_json::from_value::<ModelMetadataDto>(entry).unwrap(),
        &nessa_types::agents::AgentRegistry::compiled(),
    )
    .unwrap()
}

fn capabilities(model_id: &str) -> EffectiveCapabilities {
    let model = catalog_model(model_id);
    Antigravity::capabilities(&(), &model, model.limits(), true, true).unwrap()
}

fn profile(mode: ApprovalMode, effort: Option<&str>) -> AntigravityProfile {
    AntigravityProfile {
        model: "gemini-4-neon".into(),
        approval_mode: mode,
        effort_level: effort.map(|level| EffortLevel::new(level.into()).unwrap()),
        servers: ["mcptest".to_owned(), "mcp".to_owned()].into(),
        plan: None,
        usage: None,
        tools: Default::default(),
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
    assert_eq!(profile.started_program(), Some("antigravity"));
    let mut other = frames["initialize"].clone();
    other["agentInfo"]["name"] = "Another ACP Server".into();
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
    assert!(Antigravity::capabilities(&(), &other, other.limits(), true, true).is_err());
    let gemini = catalog_model("gemini-4-carbon");
    assert!(Antigravity::capabilities(&(), &gemini, gemini.limits(), false, true).is_err());
}

#[test]
fn spec_agent_020_antigravity_mcp_tool_names_the_server_and_tool_it_called() {
    let frames = recorded()["frames"].clone();
    let mut profile = profile(ApprovalMode::Ask, None);
    for frame in ["mcpCallStarted", "mcpCallCompleted"] {
        let update = profile.tool_call(&frames[frame]["update"]).unwrap();
        let mcp = update.mcp_tool().unwrap();
        assert_eq!((mcp.server(), mcp.tool()), ("mcptest", "report_rows"));
    }
    let review = profile
        .permission_input(&frames["mcpCallPermission"])
        .unwrap();
    assert_eq!(review.name, "mcptest/report_rows");
    assert_eq!(
        serde_json::from_str::<Value>(&review.arguments_json).unwrap()["table"],
        "stress"
    );
}

#[test]
fn spec_agent_020_antigravity_mcp_tool_a_name_no_opened_server_fits_is_a_plain_tool() {
    let frames = recorded()["frames"].clone();
    let mut profile = profile(ApprovalMode::Ask, None);
    profile.servers = ["other".to_owned()].into();
    let update = profile
        .tool_call(&frames["mcpCallStarted"]["update"])
        .unwrap();
    assert!(update.mcp_tool().is_none());
    let review = profile
        .permission_input(&frames["mcpCallPermission"])
        .unwrap();
    assert_eq!(review.name, "mcp_mcptest_report_rows");
}

#[test]
fn spec_agent_020_antigravity_mcp_tool_the_longest_opened_server_wins() {
    let servers = ["a".to_owned(), "a_b".to_owned()];
    let mcp = tools::mcp_tool("mcp_a_b_c", &servers).unwrap();
    assert_eq!((mcp.server(), mcp.tool()), ("a_b", "c"));
    assert!(tools::mcp_tool("mcp_a_", &servers).is_none());
    assert!(tools::mcp_tool("report_rows", &servers).is_none());
}

#[test]
fn spec_agent_020_antigravity_model_and_thinking_model_change_is_confirmed() {
    let reply = recorded()["frames"]["modelChangedToCarbon"].clone();
    let carbon = capabilities("gemini-4-carbon");
    let mut profile = profile(ApprovalMode::Ask, Some("high"));
    let request = profile.change_model("<session-1>", &carbon, None).unwrap();
    assert_eq!(request["configId"], "model");
    assert_eq!(request["value"], "gemini-4-carbon");
    let (mode, effort, timing) = profile.confirm_model(&reply, &carbon).unwrap();
    assert_eq!(mode, ApprovalMode::Ask);
    assert_eq!(effort.as_ref().map(|level| level.as_str()), Some("high"));
    assert_eq!(timing, ModelChangeTiming::NextTurn);
    profile.verify_session(&reply, &carbon, true).unwrap();
}

#[test]
fn spec_agent_020_antigravity_model_and_thinking_model_change_reads_auto_back() {
    let mut reply = recorded()["frames"]["modelChangedToCarbon"].clone();
    reply["configOptions"][2]["currentValue"] = "auto".into();
    let carbon = capabilities("gemini-4-carbon");
    let mut profile = profile(ApprovalMode::Auto, None);
    profile.change_model("<session-1>", &carbon, None).unwrap();
    let (mode, _, _) = profile.confirm_model(&reply, &carbon).unwrap();
    assert_eq!(mode, ApprovalMode::Auto);
}

#[test]
fn full_runs_in_the_default_mode_and_survives_a_model_change() {
    let reply = recorded()["frames"]["modelChangedToCarbon"].clone();
    let carbon = capabilities("gemini-4-carbon");
    let mut profile = profile(ApprovalMode::Auto, None);
    let request = profile
        .change_approval_mode("<session-1>", ApprovalMode::Full)
        .unwrap()
        .unwrap();
    assert_eq!(request["value"], "default");
    assert_eq!(profile.host_preset(), Some(ApprovalMode::Full));
    profile.change_model("<session-1>", &carbon, None).unwrap();
    let (mode, _, _) = profile.confirm_model(&reply, &carbon).unwrap();
    assert_eq!(mode, ApprovalMode::Full);
    for mode in [ApprovalMode::Ask, ApprovalMode::Auto] {
        profile.change_approval_mode("<session-1>", mode).unwrap();
        assert_eq!(profile.host_preset(), Some(mode));
    }
}

#[test]
fn spec_agent_020_antigravity_model_and_thinking_model_change_refuses_other_modes() {
    let carbon = capabilities("gemini-4-carbon");
    for mode in ["plan", "accept-edits"] {
        let mut reply = recorded()["frames"]["modelChangedToCarbon"].clone();
        reply["configOptions"][2]["currentValue"] = mode.into();
        let mut profile = profile(ApprovalMode::Ask, None);
        profile.change_model("<session-1>", &carbon, None).unwrap();
        assert!(profile.confirm_model(&reply, &carbon).is_err(), "{mode}");
    }
}

#[test]
fn spec_agent_021_antigravity_limit_plan_row_names_the_recorded_plan() {
    let mut profile = profile(ApprovalMode::Ask, None);
    assert_eq!(profile.account_plan(), None);
    profile.session_opened(&recorded()["frames"]["sessionNew"]);
    let plan = profile.account_plan().unwrap();
    assert_eq!(plan.name(), "Google AI Pro");
    assert_eq!(
        plan.upgrade_url(),
        Some("https://antigravity.google/g1-upgrade")
    );
    profile.session_opened(&json!({"sessionId": "later"}));
    assert_eq!(profile.account_plan(), None);
}

#[test]
fn spec_agent_021_antigravity_limit_plan_row_keeps_only_an_https_upgrade_link() {
    for (url, kept) in [
        ("https://antigravity.google/g1-upgrade", true),
        ("http://antigravity.google/g1-upgrade", false),
        ("javascript:alert(1)", false),
        ("https://", false),
        ("https:///path", false),
        ("https://example.com/a b", false),
    ] {
        let plan = AccountPlan::new("Google AI Pro", Some(url)).unwrap();
        assert_eq!(plan.upgrade_url().is_some(), kept, "{url}");
    }
    assert!(AccountPlan::new("  ", None).is_none());
    assert!(AccountPlan::new(&"x".repeat(81), None).is_none());
}
