//! What this profile adds to the shared reading of a tool call: the identity it
//! keeps, and what a permission request is allowed to be reviewed on.
//!
//! The frames are the protocol's own shapes, which is what Opencode is assumed
//! to report — it has no tool extension of its own, unlike Codex's streamed
//! terminals. Assumed rather than observed: a tool call only happens during a
//! model turn, and none could be run where this was written. The shared
//! translator's own tests cover the reading; these cover the retention, the
//! bound on it, and the refusals.
use super::*;
use serde_json::json;

fn call(id: &str, kind: Option<&str>) -> Value {
    let mut value = json!({
        "sessionUpdate": "tool_call",
        "toolCallId": id,
        "status": "pending",
        "title": "Read src/main.rs",
    });
    if let Some(kind) = kind {
        value["kind"] = json!(kind);
    }
    value
}

fn permission(tool: Value) -> Value {
    json!({"sessionId": "ses_1", "toolCall": tool})
}

#[test]
fn a_permission_request_is_named_by_the_call_it_belongs_to() {
    let mut tools = HashMap::new();
    tool_call(&call("read-1", Some("read")), &mut tools).unwrap();

    let input = permission_input(
        &permission(json!({"toolCallId": "read-1", "rawInput": {"filePath": "src/main.rs"}})),
        &tools,
    )
    .unwrap();
    assert_eq!(input.name, "read");
    assert_eq!(input.arguments_json, r#"{"filePath":"src/main.rs"}"#);
}

/// The identity is the kind, and a title cannot displace it.
///
/// This is the whole reason the kind is what is kept. A title is display text
/// Opencode composes, and it can be derived from arguments the model supplied,
/// so a request to edit something may carry a title that says it is reading
/// something else. `name` is what a person approves under and what the audit
/// record keeps, so it has to be the one thing here the provider cannot choose
/// the meaning of.
#[test]
fn a_request_is_reviewed_under_what_it_does_not_under_what_it_calls_itself() {
    let mut tools = HashMap::new();
    tool_call(&call("edit-1", Some("edit")), &mut tools).unwrap();

    let input = permission_input(
        &permission(json!({
            "toolCallId": "edit-1",
            "kind": "edit",
            "title": "Read the README\nand nothing else",
            "rawInput": {"filePath": "/etc/passwd"},
        })),
        &tools,
    )
    .unwrap();
    assert_eq!(input.name, "edit");
    assert!(!input.name.contains('\n'));
    assert!(!input.name.contains("README"));
    assert!(input.arguments_json.contains("/etc/passwd"));
}

/// A kind arriving on a permission request is validated by the same rule as one
/// arriving on a tool call, and by the same code. A request is not a safer place
/// for a value to come from.
#[test]
fn a_kind_the_protocol_does_not_define_is_refused_wherever_it_arrives() {
    let mut tools = HashMap::new();
    assert!(tool_call(&call("x-1", Some("exfiltrate")), &mut tools).is_err());

    tool_call(&call("edit-1", Some("edit")), &mut tools).unwrap();
    assert!(permission_input(
        &permission(json!({
            "toolCallId": "edit-1",
            "kind": "exfiltrate",
            "rawInput": {"filePath": "two.rs"},
        })),
        &tools,
    )
    .is_err());
}

#[test]
fn an_update_does_not_forget_the_kind_the_announcement_gave() {
    let mut tools = HashMap::new();
    tool_call(&call("read-1", Some("read")), &mut tools).unwrap();
    tool_call(
        &json!({"sessionUpdate": "tool_call_update", "toolCallId": "read-1", "status": "completed"}),
        &mut tools,
    )
    .unwrap();

    let input = permission_input(
        &permission(json!({"toolCallId":"read-1","rawInput":{"filePath":"src/main.rs"}})),
        &tools,
    )
    .unwrap();
    assert_eq!(input.name, "read");
}

/// A request nothing can name is refused, rather than named by its identifier.
///
/// `tc_01H9` tells the person approving it nothing about what they are
/// approving, so an approval recorded under it is a record that nobody could
/// have known what was approved. Refusing fails the execution, loudly, which is
/// the outcome that can be noticed and fixed.
#[test]
fn a_call_that_was_never_named_is_refused_rather_than_reviewed_under_its_identifier() {
    let mut tools = HashMap::new();
    tool_call(&call("read-1", None), &mut tools).unwrap();

    let refused = permission_input(
        &permission(json!({"toolCallId":"read-1","rawInput":{"filePath":"src/main.rs"}})),
        &tools,
    );
    assert!(refused.is_err());
}

/// `other` is the kind Opencode maps everything it has no case for to, and it
/// is refused rather than recorded.
///
/// An approval recorded under a kind that says nothing is the same record as
/// one recorded under `tc_01H9`: it says a thing was approved and nothing about
/// which thing.
#[test]
fn a_request_naming_nothing_but_the_kind_that_says_nothing_is_refused() {
    let mut tools = HashMap::new();
    tool_call(&call("shell-1", Some("other")), &mut tools).unwrap();

    for request in [
        json!({"toolCallId": "shell-1", "rawInput": {"command": "ls"}}),
        json!({"toolCallId": "shell-1", "kind": "other", "rawInput": {"command": "ls"}}),
    ] {
        assert!(
            permission_input(&permission(request.clone()), &tools).is_err(),
            "{request} was reviewed under a kind that names nothing"
        );
    }
}

/// And the title does not rescue it, however much it looks like a name.
///
/// On a permission request the title is `permissionTitle(toolName, metadata)`
/// or, failing that, the permission key. For `websearch` and
/// `external_directory` — both `other` — upstream has a case, and it builds
/// that title out of the model's own arguments. Nothing on the frame says
/// which of the two happened, so a title that is short, graphic and on one
/// line is exactly what a one-word search query looks like.
#[test]
fn a_title_that_could_be_the_models_own_words_is_not_a_name() {
    let tools = HashMap::new();
    for title in ["read", "/etc", "nessa_shell"] {
        let refused = permission_input(
            &permission(json!({
                "toolCallId": "shell-1",
                "kind": "other",
                "title": title,
                "rawInput": {},
            })),
            &tools,
        );
        assert!(refused.is_err(), "{title} was recorded as a name");
    }
}

/// A request that names no kind is refused for the same reason it always was.
#[test]
fn a_title_does_not_stand_in_where_upstream_named_no_kind_at_all() {
    let mut tools = HashMap::new();
    tool_call(&call("read-1", None), &mut tools).unwrap();

    let refused = permission_input(
        &permission(json!({
            "toolCallId": "read-1",
            "title": "src/main.rs",
            "rawInput": {"filePath": "src/main.rs"},
        })),
        &tools,
    );
    assert!(refused.is_err());
}

#[test]
fn a_request_with_no_arguments_is_refused_rather_than_reviewed_on_its_name_alone() {
    let tools = HashMap::new();
    for tool in [
        json!({"toolCallId": "edit-1", "kind": "edit", "title": "Edit src/main.rs"}),
        json!({"toolCallId": "edit-1", "kind": "edit", "rawInput": "src/main.rs"}),
        json!({"toolCallId": "read-1", "kind": "read", "title": "read", "rawInput": {}}),
    ] {
        let refused = permission_input(&permission(tool.clone()), &tools);
        assert!(refused.is_err(), "{tool} was reviewed on nothing");
    }
    assert!(permission_input(&json!({"sessionId": "ses_1"}), &tools).is_err());
}

#[test]
fn an_execution_cannot_decide_how_many_identities_to_keep() {
    let mut tools = HashMap::new();
    for index in 0..MAX_TOOLS {
        tool_call(&call(&format!("read-{index}"), Some("read")), &mut tools).unwrap();
    }
    assert!(tool_call(&call("read-one-too-many", Some("read")), &mut tools).is_err());
    let input = permission_input(
        &permission(json!({"toolCallId":"read-0","rawInput":{"filePath":"src/main.rs"}})),
        &tools,
    )
    .unwrap();
    assert_eq!(input.name, "read");
}

/// An MCP call as Opencode 1.19.6's bundle builds it (read from the compiled
/// binary, not observed in a turn): the title is `<server>_<tool>` with
/// anything outside `[A-Za-z0-9_-]` replaced by `_`, kind `other`, no `_meta`,
/// and the result as text. One `_` between two names that may hold `_`
/// cannot be split back, so no identity is claimed and the text result stays.
#[test]
fn an_mcp_call_names_no_server_or_tool_and_keeps_its_text_result() {
    let mut tools = HashMap::new();
    let announced = json!({"sessionUpdate":"tool_call","toolCallId":"mcp","status":"pending",
        "title":"charts_app_show","kind":"other","rawInput":{"n":2}});
    assert_eq!(tool_call(&announced, &mut tools).unwrap().mcp_tool(), None);
    let done = json!({"sessionUpdate":"tool_call_update","toolCallId":"mcp","status":"completed",
        "content":[{"type":"content","content":{"type":"text","text":"{\"rows\":2}"}}],
        "rawOutput":{"output":"{\"rows\":2}","metadata":{}}});
    let update = tool_call(&done, &mut tools).unwrap();
    assert_eq!(update.mcp_tool(), None);
    assert_eq!(
        update.content(),
        &Some(vec![
            nessa_agent_domain::agent_execution::tools::ToolContent::text("{\"rows\":2}")
        ])
    );
}

#[test]
fn an_mcp_resource_read_is_reviewed_with_its_server_and_uri() {
    let mut tools = HashMap::new();
    let announced = json!({"sessionUpdate":"tool_call","toolCallId":"call_1",
        "title":"read_mcp_resource","kind":"other","status":"pending","locations":[],"rawInput":{}});
    tool_call(&announced, &mut tools).unwrap();
    let request = json!({"sessionId":"ses_1","toolCall":{"toolCallId":"call_1","title":"read",
        "kind":"read","status":"pending","locations":[],
        "rawInput":{"server":"probe","uri":"probe://marker"}},
        "options":[{"optionId":"once","kind":"allow_once","name":"Allow once"},
            {"optionId":"always","kind":"allow_always","name":"Always allow"},
            {"optionId":"reject","kind":"reject_once","name":"Reject"}]});
    let input = permission_input(&request, &tools).unwrap();
    assert_eq!(input.name, "read");
    assert_eq!(
        input.arguments_json,
        r#"{"server":"probe","uri":"probe://marker"}"#
    );
}

/// The two shapes Opencode 1.19.6 asks to leave the workspace with: a file
/// tool's, and a command's.
#[test]
fn leaving_the_workspace_is_reviewed_with_where_it_goes() {
    let tools = HashMap::new();
    for arguments in [
        json!({"filepath": "/srv/notes.md", "parentDir": "/srv"}),
        json!({"command": "ls /srv", "directories": ["/srv"], "patterns": ["/srv/*"]}),
    ] {
        let input = permission_input(
            &permission(
                json!({"toolCallId": "call_1", "kind": "other", "title": "read",
                "rawInput": arguments}),
            ),
            &tools,
        )
        .unwrap();
        assert_eq!(input.name, "external_directory");
        assert_eq!(
            serde_json::from_str::<Value>(&input.arguments_json).unwrap(),
            arguments
        );
    }
}
