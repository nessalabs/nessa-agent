use crate::cli::application::surface::{prepare, PrepareError};
use crate::cli::application::{
    invoke, tools, BrowserToken, CliError, Gateway, GatewayCallError, GatewayIdentity, TokenRequest,
};
use crate::cli::infrastructure::serve_mcp;
use serde_json::{json, Value};
use std::io::Cursor;

struct Recording {
    identity: GatewayIdentity,
    calls: Vec<(String, Value)>,
    result: Result<Value, GatewayCallError>,
}

impl Gateway for Recording {
    fn identity(&self) -> &GatewayIdentity {
        &self.identity
    }
    fn health(&mut self) -> Result<(), CliError> {
        Ok(())
    }
    fn issue(&mut self, _request: TokenRequest) -> Result<BrowserToken, CliError> {
        Err(CliError::Protocol)
    }
    fn call(&mut self, method: &str, params: Value) -> Result<Value, GatewayCallError> {
        self.calls.push((method.to_owned(), params));
        self.result.clone()
    }
}

fn recording(result: Result<Value, GatewayCallError>) -> Recording {
    Recording {
        identity: GatewayIdentity {
            gateway_id: "gateway".into(),
            organization_id: "org".into(),
            principal_id: "caller".into(),
            expires_at: None,
        },
        calls: Vec::new(),
        result,
    }
}

#[test]
fn a_cli_call_and_an_mcp_call_send_the_same_method() {
    let health = json!({"ok": true, "uptimeMs": 42});
    let mut cli = recording(Ok(health.clone()));
    assert_eq!(
        invoke(&mut cli, "gateway.getHealth", json!({})).unwrap(),
        health
    );

    let text = health.to_string();
    let mut mcp = recording(Ok(health));
    let input = concat!(
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"gateway.getHealth","arguments":{}}}"#,
        "\n",
    );
    let mut output = Vec::new();
    serve_mcp(&mut mcp, Cursor::new(input), &mut output).unwrap();
    assert_eq!(cli.calls, mcp.calls);
    assert_eq!(cli.calls, vec![("gateway.getHealth".into(), json!({}))]);
    let reply = String::from_utf8(output).unwrap();
    let call = reply
        .lines()
        .nth(1)
        .and_then(|line| serde_json::from_str::<Value>(line).ok())
        .expect("tools/call reply");
    assert_eq!(call["result"]["isError"], false);
    assert_eq!(call["result"]["content"][0]["text"], text);
}

#[test]
fn a_gateway_refusal_keeps_its_code_and_schema_failures_are_not_sent() {
    let mut refused = recording(Err(GatewayCallError::Refused {
        code: "not_allowed".into(),
    }));
    let error = invoke(&mut refused, "gateway.getHealth", json!({})).unwrap_err();
    assert_eq!(error.code, "not_allowed");
    assert_eq!(refused.calls.len(), 1);

    let mut gateway = recording(Ok(json!({})));
    let error = invoke(&mut gateway, "gateway.getHealth", json!({"extra": true})).unwrap_err();
    assert_eq!(error.code, "invalid_request");
    assert!(gateway.calls.is_empty());

    let error = invoke(&mut gateway, "connection.authenticate", json!({})).unwrap_err();
    assert_eq!(error.code, "invalid_request");
    assert!(error.detail.contains("already_authenticated"));
    assert!(gateway.calls.is_empty());
}

#[test]
fn the_agent_name_bound_is_utf8_bytes() {
    let base = json!({
        "sessionId": "00000000-0000-4000-8000-000000000001",
        "requestId": "create",
    });
    let mut accepted = base.clone();
    accepted["agent"] = json!("😀".repeat(8));
    let mut gateway = recording(Ok(json!({"sessionId": accepted["sessionId"]})));
    invoke(&mut gateway, "sessions.create", accepted).unwrap();
    assert_eq!(gateway.calls.len(), 1);

    let mut rejected = base;
    rejected["agent"] = json!("😀".repeat(9));
    let error = invoke(&mut gateway, "sessions.create", rejected).unwrap_err();
    assert_eq!(error.code, "invalid_request");
    assert_eq!(gateway.calls.len(), 1);
}

#[test]
fn mcp_lists_each_exposed_method_and_not_an_excluded_one() {
    let listed = tools();
    let names: Vec<_> = listed
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"gateway.getHealth"));
    assert!(names.contains(&"sessions.list"));
    assert!(!names.contains(&"connection.authenticate"));
    assert!(!names.contains(&"attachments.writeUpload"));
    assert!(!names.contains(&"sessions.followView"));
    let health = listed
        .iter()
        .find(|tool| tool["name"] == "gateway.getHealth")
        .unwrap();
    assert_eq!(health["annotations"]["readOnlyHint"], true);
    assert_eq!(health["annotations"]["destructiveHint"], false);
    assert_eq!(health["inputSchema"]["additionalProperties"], false);
    let delete = listed
        .iter()
        .find(|tool| tool["name"] == "sessions.delete")
        .unwrap();
    assert_eq!(delete["annotations"]["readOnlyHint"], false);
    assert_eq!(delete["annotations"]["destructiveHint"], true);
    let create = listed
        .iter()
        .find(|tool| tool["name"] == "sessions.create")
        .unwrap();
    assert_eq!(create["inputSchema"]["type"], "object");
    assert!(create["inputSchema"].get("$ref").is_none());
    assert!(create["inputSchema"]["properties"]
        .get("sessionId")
        .is_some());
}

#[test]
fn spec_wtsetup_002_no_agent_answers() {
    let listed = tools();
    let names: Vec<_> = listed.iter().map(|tool| &tool["name"]).collect();
    assert!(names.contains(&&json!("sessions.getSetup")));
    for method in [
        "sessions.answerSetup",
        "sessions.retrySetup",
        "sessions.closeSetup",
        "worktrees.setSetup",
    ] {
        assert!(!names.contains(&&json!(method)), "{method}");
        let mut gateway = recording(Ok(json!({})));
        invoke(&mut gateway, method, json!({})).unwrap_err();
        assert!(gateway.calls.is_empty(), "{method}");
    }
}

#[test]
fn spec_wtlist_005_no_agent_removes() {
    let listed = tools();
    let names: Vec<_> = listed.iter().map(|tool| &tool["name"]).collect();
    assert!(names.contains(&&json!("worktrees.list")));
    for method in ["worktrees.remove", "worktrees.restore"] {
        assert!(!names.contains(&&json!(method)), "{method}");
        let mut gateway = recording(Ok(json!({})));
        invoke(&mut gateway, method, json!({})).unwrap_err();
        assert!(gateway.calls.is_empty(), "{method}");
    }
}

fn mcp_tools_contract() -> Value {
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "type": "object",
        "required": ["tools"],
        "additionalProperties": false,
        "properties": {
            "tools": {
                "type": "array",
                "items": {
                    "type": "object",
                    "required": ["name", "inputSchema"],
                    "additionalProperties": false,
                    "properties": {
                        "name": {"type": "string", "minLength": 1},
                        "description": {"type": "string"},
                        "inputSchema": {
                            "type": "object",
                            "required": ["type"],
                            "properties": {
                                "type": {"const": "object"},
                                "properties": {"type": "object"},
                                "required": {"type": "array", "items": {"type": "string"}}
                            }
                        },
                        "annotations": {
                            "type": "object",
                            "properties": {
                                "readOnlyHint": {"type": "boolean"},
                                "destructiveHint": {"type": "boolean"},
                                "idempotentHint": {"type": "boolean"},
                                "openWorldHint": {"type": "boolean"}
                            }
                        }
                    }
                }
            }
        }
    })
}

#[test]
fn tools_list_matches_the_mcp_tool_contract() {
    let input = concat!(
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
        "\n",
    );
    let mut gateway = recording(Ok(json!({})));
    let mut output = Vec::new();
    serve_mcp(&mut gateway, Cursor::new(input), &mut output).unwrap();
    let reply = String::from_utf8(output).unwrap();
    let listed = reply
        .lines()
        .nth(1)
        .and_then(|line| serde_json::from_str::<Value>(line).ok())
        .expect("tools/list reply");
    let document = json!({"tools": listed["result"]["tools"].clone()});
    let validator = jsonschema::options()
        .offline()
        .build(&mcp_tools_contract())
        .expect("MCP tool contract");
    assert!(
        validator.is_valid(&document),
        "{}",
        validator.validate(&document).expect_err("invalid catalog")
    );
    assert!(gateway.calls.is_empty());
}

#[test]
fn spec_contract_022_nessa_call_waits_as_long_as_the_method_says() {
    use crate::cli::infrastructure::surface_call_wait;
    let seconds = |method: &str, params: Value| surface_call_wait(method, &params).as_secs();
    assert_eq!(seconds("mcpApps.callTool", json!({})), 375);
    assert_eq!(seconds("sessions.delete", json!({})), 375);
    assert_eq!(seconds("gateway.getHealth", json!({})), 375);
    assert_eq!(seconds("computeGroups.start", json!({})), 2_705);
    assert_eq!(
        seconds("computeGroups.runScript", json!({ "seconds": 600 })),
        755
    );
}

#[test]
fn nessa_mcp_serves_drive_nessa_skill_with_verified_manifest() {
    use nessa_agent_domain::mcp_skills::{SkillFileUri, EXTENSION};

    let input = concat!(
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2026-07-28"}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":2,"method":"skills/list","params":{}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":3,"method":"skills/get","params":{"uri":"skill://drive-nessa/SKILL.md"}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":4,"method":"resources/read","params":{"uri":"skill://drive-nessa/SKILL.md"}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":5,"method":"resources/directory/read","params":{"uri":"skill://drive-nessa/references"}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":6,"method":"skills/get","params":{"uri":"skill://missing/SKILL.md"}}"#,
        "\n",
    );
    let mut gateway = recording(Ok(json!({})));
    let mut output = Vec::new();
    serve_mcp(&mut gateway, Cursor::new(input), &mut output).unwrap();
    let replies: Vec<Value> = String::from_utf8(output)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(replies.len(), 6);

    assert_eq!(replies[0]["result"]["protocolVersion"], "2026-07-28");
    assert_eq!(
        replies[0]["result"]["capabilities"]["extensions"][EXTENSION]["directoryRead"],
        json!(true)
    );
    assert!(replies[0]["result"]["instructions"]
        .as_str()
        .unwrap()
        .contains("skill://drive-nessa/SKILL.md"));

    assert_eq!(
        replies[1]["result"]["skills"][0]["uri"],
        "skill://drive-nessa/SKILL.md"
    );
    assert_eq!(replies[1]["result"]["resultType"], "complete");

    assert_eq!(
        replies[2]["result"]["skill"],
        replies[1]["result"]["skills"][0]
    );

    let skill_text = replies[3]["result"]["contents"][0]["text"]
        .as_str()
        .unwrap();
    let entry = crate::cli::application::skills()
        .get("skill://drive-nessa/SKILL.md")
        .unwrap();
    entry
        .verify_file(&SkillFileUri::from(entry.uri()), skill_text.as_bytes())
        .expect("served SKILL.md matches its manifest digest and frontmatter");

    let refs = replies[4]["result"]["resources"].as_array().unwrap();
    assert_eq!(refs.len(), 2);

    assert_eq!(replies[5]["error"]["code"], -32602);
    assert!(gateway.calls.is_empty());
}

#[test]
fn nessa_mcp_answers_every_pinned_agent_with_a_revision_it_accepts() {
    let clients: Value =
        serde_json::from_str(include_str!("../../../../scripts/agents/mcp-clients.json")).unwrap();
    for (agent, recorded) in clients["agents"].as_object().unwrap() {
        let asks = recorded["asks"].as_str().unwrap();
        let input = format!(
            "{}\n",
            json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": asks}})
        );
        let mut gateway = recording(Ok(json!({})));
        let mut output = Vec::new();
        serve_mcp(&mut gateway, Cursor::new(input), &mut output).unwrap();
        let reply: Value =
            serde_json::from_str(String::from_utf8(output).unwrap().lines().next().unwrap())
                .unwrap();
        let answered = &reply["result"]["protocolVersion"];
        let accepted = recorded["accepts"] == "any"
            || recorded["accepts"].as_array().unwrap().contains(answered);
        assert!(accepted, "{agent} asks {asks} and is answered {answered}");
    }
}

#[test]
fn transcript_reads_use_the_same_cli_and_mcp_contract() {
    let id = "00000000-0000-4000-8000-000000000001";
    for (method, params) in [
        ("sessions.getIdentity", json!({"sessionId":id})),
        (
            "sessions.getTranscript",
            json!({"sessionId":id, "limit":1,"includeTools":true}),
        ),
        (
            "sessions.searchTranscript",
            json!({"sessionId":id,"query":"word"}),
        ),
        (
            "attachments.read",
            json!({"sessionId":id,"attachmentId":format!("sha256:{}","a".repeat(64)),"offset":2}),
        ),
    ] {
        let mut cli = recording(Ok(json!({})));
        invoke(&mut cli, method, params.clone()).unwrap();
        let mut mcp = recording(Ok(json!({})));
        let init = json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}});
        let call = json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":method,"arguments":params}});
        let mut output = Vec::new();
        serve_mcp(
            &mut mcp,
            Cursor::new(format!("{init}\n{call}\n")),
            &mut output,
        )
        .unwrap();
        assert_eq!(mcp.calls, cli.calls);
        assert_eq!(cli.calls, vec![(method.to_owned(), params)]);
        assert!(tools()
            .iter()
            .any(|t| t["name"] == method && t["annotations"]["readOnlyHint"] == true));
    }
}

#[tokio::test]
async fn a_surface_call_without_the_grant_is_forbidden_by_cedar() {
    let prepared = crate::cli::application::prepare("gateway.getHealth", &json!({}))
        .expect("gateway.getHealth is a surface method");
    let nessa_protocol::protocol::OutgoingMessage::Response(denied) =
        nessa_gateway::product::surface_dispatch_fixture(false, &prepared.method, prepared.params)
            .await
    else {
        panic!("response expected")
    };
    assert!(!denied.ok);
    assert_eq!(denied.error.unwrap().code, "not_allowed");

    let prepared = crate::cli::application::prepare("gateway.getHealth", &json!({})).unwrap();
    let nessa_protocol::protocol::OutgoingMessage::Response(allowed) =
        nessa_gateway::product::surface_dispatch_fixture(true, &prepared.method, prepared.params)
            .await
    else {
        panic!("response expected")
    };
    assert!(allowed.ok);
    assert_eq!(allowed.payload.unwrap()["uptimeMs"], 42);
}

#[test]
fn every_method_of_every_area_is_offered_or_left_out_for_a_reason() {
    let manifest: Value = serde_json::from_str(nessa_product_values::schema::MANIFEST_JSON)
        .expect("the manifest is JSON");
    let unknown: Vec<_> = manifest["methods"]
        .as_object()
        .expect("the manifest lists methods")
        .keys()
        .filter(|method| matches!(prepare(method, &json!({})), Err(PrepareError::Unknown)))
        .collect();
    assert_eq!(unknown, Vec::<&String>::new());
}
