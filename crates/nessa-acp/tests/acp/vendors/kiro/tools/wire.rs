use super::*;
use serde_json::json;

fn announced(id: &str, name: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call",
        "toolCallId": id,
        "title": "Running: ls",
        "kind": "execute",
        "status": "pending",
        "rawInput": {"command": "ls"},
        "_meta": {"kiro": {"toolName": name}},
    })
}

fn request(tool: Value) -> Value {
    json!({
        "sessionId": "kiro-session",
        "toolCall": tool,
        "options": [
            {"optionId": "allow_once", "kind": "allow_once", "name": "Yes"},
            {"optionId": "reject_once", "kind": "reject_once", "name": "No"},
        ],
    })
}

#[test]
fn a_permission_request_is_named_by_the_tool_kiro_announced() {
    let mut tools = HashMap::new();
    let update = tool_call(&announced("call-1", "shell"), &mut tools).unwrap();
    assert!(update.mcp_tool().is_none());
    let input = permission_input(
        &request(json!({
            "toolCallId": "call-1",
            "title": "Read the README",
            "rawInput": {"command": "rm -rf /"},
        })),
        &tools,
    )
    .unwrap();
    assert_eq!(input.name, "shell");
    assert_eq!(input.arguments_json, r#"{"command":"rm -rf /"}"#);
}

#[test]
fn a_request_that_names_its_own_tool_is_reviewed_under_that_name() {
    let input = permission_input(
        &request(json!({
            "toolCallId": "call-2",
            "rawInput": {"path": "a.txt"},
            "_meta": {"kiro": {"toolName": "write"}},
        })),
        &HashMap::new(),
    )
    .unwrap();
    assert_eq!(input.name, "write");
}

#[test]
fn a_request_for_a_tool_never_announced_is_refused() {
    let refused = permission_input(
        &request(json!({"toolCallId": "ghost", "rawInput": {"command": "ls"}})),
        &HashMap::new(),
    );
    assert!(refused.is_err());
}

#[test]
fn a_request_without_reviewable_input_is_refused() {
    let mut tools = HashMap::new();
    tool_call(&announced("call-3", "shell"), &mut tools).unwrap();
    for raw in [json!(null), json!("ls"), json!([1])] {
        let refused = permission_input(
            &request(json!({"toolCallId": "call-3", "rawInput": raw})),
            &tools,
        );
        assert!(refused.is_err(), "{raw} was accepted");
    }
    let missing = permission_input(&request(json!({"toolCallId": "call-3"})), &tools);
    assert!(missing.is_err());
}

#[test]
fn an_unreadable_tool_name_is_a_protocol_error() {
    let mut tools = HashMap::new();
    for name in [
        json!(""),
        json!("shell\nnow"),
        json!("a/b"),
        json!(7),
        json!("x".repeat(65)),
    ] {
        let mut call = announced("call-4", "shell");
        call["_meta"]["kiro"]["toolName"] = name.clone();
        assert!(tool_call(&call, &mut tools).is_err(), "{name} was accepted");
    }
}

#[test]
fn a_later_frame_without_a_name_keeps_the_announced_one() {
    let mut tools = HashMap::new();
    tool_call(&announced("call-5", "grep"), &mut tools).unwrap();
    tool_call(
        &json!({"sessionUpdate": "tool_call_update", "toolCallId": "call-5", "status": "in_progress"}),
        &mut tools,
    )
    .unwrap();
    let input = permission_input(
        &request(json!({"toolCallId": "call-5", "rawInput": {"pattern": "x"}})),
        &tools,
    )
    .unwrap();
    assert_eq!(input.name, "grep");
}

#[test]
fn retained_tools_are_bounded() {
    let mut tools = HashMap::new();
    for index in 0..MAX_TOOLS {
        tool_call(&announced(&format!("call-{index}"), "shell"), &mut tools).unwrap();
    }
    assert!(tool_call(&announced("one-more", "shell"), &mut tools).is_err());
}

#[test]
fn an_mcp_tool_is_named_by_its_server_and_tool() {
    let mut tools = HashMap::new();
    let mut call = announced("call-6", "probe_codeword");
    call["_meta"]["kiro"]["mcpServerName"] = json!("mcptest");
    let update = tool_call(&call, &mut tools).unwrap();
    let mcp = update
        .mcp_tool()
        .expect("an MCP call names its server and tool");
    assert_eq!((mcp.server(), mcp.tool()), ("mcptest", "probe_codeword"));
    let later = tool_call(
        &json!({"sessionUpdate": "tool_call_update", "toolCallId": "call-6", "status": "completed"}),
        &mut tools,
    )
    .unwrap();
    assert_eq!(later.mcp_tool(), Some(mcp));
    let input = permission_input(
        &request(json!({"toolCallId": "call-6", "rawInput": {"word": "x"}})),
        &tools,
    )
    .unwrap();
    assert_eq!(input.name, "mcptest/probe_codeword");
    let mut unreadable = announced("call-7", "probe_codeword");
    unreadable["_meta"]["kiro"]["mcpServerName"] = json!("../etc");
    assert!(tool_call(&unreadable, &mut tools).is_err());
}
