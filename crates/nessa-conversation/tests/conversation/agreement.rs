use crate::application::{MAX_LISTED_CONVERSATIONS, MAX_POLICY_REVISION};
use nessa_agent_domain::agent_execution::tools::{MAX_MCP_NAME_BYTES, MAX_TOOL_INPUT_BYTES};
use nessa_agent_domain::mcp_apps::MAX_UI_URI_BYTES;
use nessa_session_view::agent_view::MAX_PAGE_BYTES;
use nessa_session_view::domain::{ConversationPreview, ConversationTitle, LATEST_TIME_MS};
use nessa_session_view::view::{
    MAX_ASK_ASSUMPTIONS, MAX_ASK_BACKGROUND_BYTES, MAX_ASK_CHOICE_DETAIL_BYTES, MAX_ASK_LINE_BYTES,
    MAX_DECISION_ANSWER_BYTES, MAX_STRUCTURED_CONTENT_BYTES, MAX_TOOL_CHANGES,
    MAX_TOOL_CHANGE_PATH_BYTES, MAX_TOOL_CHANGE_SIDE_BYTES, MAX_TOOL_STEPS,
};
use nessa_sync::replication::catalogue::MAX_CATALOGUE_ENTRIES;
use serde_json::Value;

fn schema() -> Value {
    nessa_product_values::schema::area_schema(
        "sessions",
        nessa_contract_sessions::schema::SCHEMA_JSON,
    )
}

#[test]
fn the_list_schema_states_the_bounds_the_summary_rules_keep() {
    let schema = schema();
    let summary = &schema["$defs"]["SessionSummary"]["properties"];
    assert_eq!(
        summary["preview"]["x-utf8MaxBytes"].as_u64(),
        Some(ConversationPreview::MAX_BYTES as u64)
    );
    let title_bytes = summary["title"]["x-utf8MaxBytes"].as_u64().unwrap();
    assert!(ConversationTitle::MAX_CHARS as u64 * 4 <= title_bytes);
    for field in ["createdAtMs", "updatedAtMs"] {
        assert_eq!(
            summary[field]["maximum"].as_u64(),
            Some(LATEST_TIME_MS),
            "{field}"
        );
    }
    assert_eq!(
        schema["$defs"]["SessionView"]["properties"]["serverNowMs"]["maximum"].as_u64(),
        Some(LATEST_TIME_MS)
    );
    assert_eq!(
        schema["$defs"]["SessionsListResult"]["properties"]["items"]["maxItems"].as_u64(),
        Some(MAX_LISTED_CONVERSATIONS as u64)
    );
    assert_eq!(
        schema["$defs"]["SessionsListAllResult"]["properties"]["items"]["maxItems"].as_u64(),
        Some(MAX_CATALOGUE_ENTRIES as u64)
    );
    assert_eq!(
        schema["$defs"]["SessionsListDecisionsResult"]["properties"]["items"]["maxItems"].as_u64(),
        Some(nessa_session_view::view::MAX_DECISIONS_LISTED as u64)
    );
}

#[test]
fn an_ask_states_the_write_up_bounds_the_view_keeps() {
    let schema = schema();
    let defs = &schema["$defs"];
    assert_eq!(
        defs["OwnerAskChoice"]["properties"]["detail"]["x-utf8MaxBytes"].as_u64(),
        Some(MAX_ASK_CHOICE_DETAIL_BYTES as u64)
    );
    assert_eq!(
        defs["OwnerAsk"]["properties"]["background"]["x-utf8MaxBytes"].as_u64(),
        Some(MAX_ASK_BACKGROUND_BYTES as u64)
    );
    assert_eq!(
        defs["OwnerAsk"]["properties"]["assumptions"]["maxItems"].as_u64(),
        Some(MAX_ASK_ASSUMPTIONS as u64)
    );
    assert_eq!(
        defs["OwnerAskAssumption"]["properties"]["text"]["x-utf8MaxBytes"].as_u64(),
        Some(MAX_ASK_LINE_BYTES as u64)
    );
    assert_eq!(
        defs["OwnerDecisionOutcome"]["properties"]["reason"]["x-utf8MaxBytes"].as_u64(),
        Some(MAX_DECISION_ANSWER_BYTES as u64)
    );
}

#[test]
fn a_read_states_the_same_title_bound_as_the_list() {
    let schema = schema();
    let view = &schema["$defs"]["SessionView"];
    let summary = &schema["$defs"]["SessionSummary"]["properties"];
    assert_eq!(
        view["properties"]["title"]["x-utf8MaxBytes"],
        summary["title"]["x-utf8MaxBytes"]
    );
    let title_bytes = view["properties"]["title"]["x-utf8MaxBytes"]
        .as_u64()
        .unwrap();
    assert!(ConversationTitle::MAX_CHARS as u64 * 4 <= title_bytes);
    assert!(view["required"]
        .as_array()
        .unwrap()
        .contains(&Value::from("title")));
}

#[test]
fn a_rename_states_the_title_bound_the_domain_keeps() {
    let schema = schema();
    let title = &schema["$defs"]["SessionsRenameParams"]["properties"]["title"];
    assert_eq!(
        title["maxLength"].as_u64(),
        Some(ConversationTitle::MAX_CHARS as u64)
    );
    assert_eq!(
        title["x-utf8MaxBytes"].as_u64(),
        Some(ConversationTitle::MAX_CHARS as u64 * 4)
    );
    let shown = schema["$defs"]["SessionSummary"]["properties"]["title"]["x-utf8MaxBytes"]
        .as_u64()
        .unwrap();
    assert!(title["x-utf8MaxBytes"].as_u64().unwrap() <= shown);
}

#[test]
fn a_tool_states_the_mcp_name_and_structured_result_bounds_the_view_keeps() {
    let schema = schema();
    let tool = &schema["$defs"]["SessionTool"]["properties"];
    assert_eq!(
        tool["structuredContent"]["x-utf8MaxBytes"].as_u64(),
        Some(MAX_STRUCTURED_CONTENT_BYTES as u64)
    );
    assert_eq!(
        tool["input"]["x-utf8MaxBytes"].as_u64(),
        Some(MAX_TOOL_INPUT_BYTES as u64)
    );
    assert_eq!(
        tool["changes"]["maxItems"].as_u64(),
        Some(MAX_TOOL_CHANGES as u64)
    );
    assert_eq!(
        tool["steps"]["maxItems"].as_u64(),
        Some(MAX_TOOL_STEPS as u64)
    );
    let change = &schema["$defs"]["SessionToolChange"]["properties"];
    assert_eq!(
        change["path"]["x-utf8MaxBytes"].as_u64(),
        Some(MAX_TOOL_CHANGE_PATH_BYTES as u64)
    );
    for side in ["before", "after"] {
        assert_eq!(
            change[side]["x-utf8MaxBytes"].as_u64(),
            Some(MAX_TOOL_CHANGE_SIDE_BYTES as u64),
            "{side}"
        );
    }
    let mcp = &schema["$defs"]["SessionMcpTool"]["properties"];
    for field in ["server", "tool"] {
        assert_eq!(
            mcp[field]["x-utf8MaxBytes"].as_u64(),
            Some(MAX_MCP_NAME_BYTES as u64),
            "{field}"
        );
    }
    assert_eq!(
        mcp["resourceUri"]["x-utf8MaxBytes"].as_u64(),
        Some(MAX_UI_URI_BYTES as u64)
    );
    assert_eq!(
        mcp["argumentsJson"]["x-utf8MaxBytes"].as_u64(),
        Some(nessa_agent_domain::agent_execution::tools::MAX_MCP_ARGUMENTS_BYTES as u64)
    );
}

#[test]
fn an_app_calls_schema_states_the_bounds_the_gateway_keeps() {
    use crate::application::RESOURCE_TICKET_LIFETIME_MS;
    use nessa_agent_domain::mcp_apps::MAX_UI_HTML_BYTES;
    use nessa_mcp_servers::domain::{MAX_APP_ARGUMENTS_BYTES, MAX_APP_RESULT_BYTES};
    let schema = schema();
    let defs = &schema["$defs"];
    let arguments = &defs["McpAppsCallToolParams"]["properties"]["argumentsJson"];
    assert_eq!(
        arguments["x-utf8MaxBytes"].as_u64(),
        Some(MAX_APP_ARGUMENTS_BYTES as u64)
    );
    assert!(
        arguments["x-utf8MaxBytes"].as_u64()
            <= defs["SessionPermission"]["properties"]["argumentsJson"]["x-utf8MaxBytes"].as_u64()
    );
    assert_eq!(
        arguments["x-utf8MaxBytes"],
        defs["SessionMcpTool"]["properties"]["argumentsJson"]["x-utf8MaxBytes"]
    );
    assert_eq!(
        defs["McpAppsCallToolResult"]["properties"]["resultJson"]["x-utf8MaxBytes"].as_u64(),
        Some(MAX_APP_RESULT_BYTES as u64)
    );
    let read = &defs["McpAppsGetResourceResult"]["properties"];
    assert_eq!(
        read["size"]["maximum"].as_u64(),
        Some(MAX_UI_HTML_BYTES as u64)
    );
    assert_eq!(
        read["expiresInMs"]["const"].as_u64(),
        Some(RESOURCE_TICKET_LIFETIME_MS)
    );
}

#[test]
fn an_apps_message_and_context_schemas_state_the_bounds_the_gateway_keeps() {
    use crate::application::ConversationLimits;
    use nessa_agent_domain::agent_execution::{
        executions::ExecutionId,
        prompts::{AppModelContext, McpAppSource, PersonWords, UserMessage},
        tools::MAX_MCP_NAME_BYTES,
    };
    let schema = schema();
    let defs = &schema["$defs"];
    let bytes = |value: &Value| value["x-utf8MaxBytes"].as_u64().unwrap() as usize;
    let text = &defs["McpAppsSendMessageParams"]["properties"]["text"];
    assert_eq!(bytes(text), ConversationLimits::default().max_input_bytes);
    assert_eq!(
        bytes(text),
        bytes(&defs["SessionSendParams"]["properties"]["text"])
    );
    assert_eq!(
        bytes(&defs["SessionPending"]["properties"]["text"]),
        ConversationLimits::default().max_input_bytes
    );
    assert_eq!(
        defs["SessionPersonWords"]["properties"]["text"]["maxLength"],
        PersonWords::MAX_TEXT_BYTES
    );
    assert_eq!(
        PersonWords::MAX_TEXT_BYTES,
        ConversationLimits::default().max_input_bytes
    );
    let described = text["description"].as_str().unwrap();
    assert!(described.contains(&format!(
        "at most {} UTF-8 bytes",
        ConversationLimits::default().max_input_bytes
    )));
    let room = crate::application::MAX_APP_REVIEW_BYTES;
    let spelled = format!("{} {:03}", room / 1000, room % 1000);
    assert!(
        described.contains(&format!("the {spelled} bytes")),
        "{described}"
    );
    let context = &defs["McpAppsSetModelContextParams"];
    assert_eq!(
        bytes(&context["properties"]["text"]),
        AppModelContext::MAX_BYTES
    );
    assert_eq!(
        bytes(&context["properties"]["structuredContentJson"]),
        AppModelContext::MAX_BYTES
    );
    let description = context["description"].as_str().unwrap();
    assert!(description.contains(&format!(
        "at most {} UTF-8 bytes",
        AppModelContext::MAX_BYTES
    )));
    assert!(description.contains(&format!(
        "at most {} mounts",
        UserMessage::MAX_APP_MODEL_CONTEXTS
    )));
    let app = &defs["SessionMessageMcpApp"]["properties"];
    assert_eq!(bytes(&app["turnId"]), ExecutionId::MAX_BYTES);
    assert_eq!(bytes(&app["toolId"]), McpAppSource::MAX_TOOL_ID_BYTES);
    assert_eq!(bytes(&app["server"]), MAX_MCP_NAME_BYTES);
    assert_eq!(bytes(&app["tool"]), MAX_MCP_NAME_BYTES);
}

#[test]
fn a_share_states_the_policy_revision_bound_the_gateway_keeps() {
    let schema = schema();
    let defs = &schema["$defs"];
    for params in ["GrantsSetParams", "GrantsRevokeParams"] {
        assert_eq!(
            defs[params]["properties"]["ifRevision"]["maximum"].as_u64(),
            Some(MAX_POLICY_REVISION),
            "{params}"
        );
    }
    assert_eq!(
        defs["GrantsSetResult"]["properties"]["revision"]["maximum"].as_u64(),
        Some(MAX_POLICY_REVISION)
    );
    assert_eq!(
        defs["GrantsSetResult"]["properties"]["revision"]["minimum"].as_u64(),
        Some(1)
    );
    assert_eq!(
        defs["SessionShare"]["properties"]["revision"]["minimum"].as_u64(),
        Some(1)
    );
}

#[test]
fn decision_log_and_overview_bounds_match_schema() {
    use crate::application::{
        MAX_DECISION_CURSOR_CHARS, MAX_DECISION_PROJECT_ID_CHARS, MAX_DECISION_TAUGHT_BYTES,
        MAX_LOG_LIMIT, MAX_OVERVIEW_PROJECTS, MAX_OVERVIEW_RECENT, OVERVIEW_DAYS,
    };
    let schema = schema();
    let defs = &schema["$defs"];
    assert_eq!(
        defs["DecisionsExplainParams"]["properties"]["reason"]["x-utf8MaxBytes"].as_u64(),
        Some(MAX_DECISION_ANSWER_BYTES as u64)
    );
    assert_eq!(
        defs["DecisionsListSettledParams"]["properties"]["projectId"]["minLength"].as_u64(),
        Some(1)
    );
    assert_eq!(
        defs["DecisionsListSettledParams"]["properties"]["projectId"]["maxLength"].as_u64(),
        Some(MAX_DECISION_PROJECT_ID_CHARS as u64)
    );
    assert_eq!(
        defs["DecisionsListSettledParams"]["properties"]["after"]["minLength"].as_u64(),
        Some(1)
    );
    assert_eq!(
        defs["DecisionsListSettledParams"]["properties"]["after"]["maxLength"].as_u64(),
        Some(MAX_DECISION_CURSOR_CHARS as u64)
    );
    assert_eq!(
        defs["DecisionsListSettledParams"]["properties"]["limit"]["maximum"].as_u64(),
        Some(MAX_LOG_LIMIT as u64)
    );
    assert_eq!(
        defs["DecisionsListSettledResult"]["properties"]["items"]["maxItems"].as_u64(),
        Some(MAX_LOG_LIMIT as u64)
    );
    assert_eq!(
        defs["DecisionsGetOverviewParams"]["properties"]["projectId"]["minLength"].as_u64(),
        Some(1)
    );
    assert_eq!(
        defs["DecisionsGetOverviewParams"]["properties"]["projectId"]["maxLength"].as_u64(),
        Some(MAX_DECISION_PROJECT_ID_CHARS as u64)
    );
    assert_eq!(
        defs["DecisionRecentRow"]["properties"]["taught"]["x-utf8MaxBytes"].as_u64(),
        Some(MAX_DECISION_TAUGHT_BYTES as u64)
    );
    assert_eq!(
        defs["DecisionsGetOverviewResult"]["properties"]["projectId"]["minLength"].as_u64(),
        Some(1)
    );
    assert_eq!(
        defs["DecisionsGetOverviewResult"]["properties"]["projectId"]["maxLength"].as_u64(),
        Some(MAX_DECISION_PROJECT_ID_CHARS as u64)
    );
    assert_eq!(
        defs["DecisionsGetOverviewResult"]["properties"]["days"]["maxItems"].as_u64(),
        Some(OVERVIEW_DAYS as u64)
    );
    assert_eq!(
        defs["DecisionsGetOverviewResult"]["properties"]["projects"]["maxItems"].as_u64(),
        Some(MAX_OVERVIEW_PROJECTS as u64)
    );
    assert_eq!(
        defs["DecisionsGetOverviewResult"]["properties"]["recent"]["maxItems"].as_u64(),
        Some(MAX_OVERVIEW_RECENT as u64)
    );
}

#[test]
fn spec_chatview_020_the_schema_states_the_largest_page_a_card_shows() {
    let schema = schema();
    assert_eq!(
        schema["$defs"]["SessionPageFile"]["properties"]["size"]["maximum"].as_u64(),
        Some(MAX_PAGE_BYTES)
    );
}
