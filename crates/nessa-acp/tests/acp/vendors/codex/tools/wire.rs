//! Codex's own tool frames reach the shared vocabulary without losing what they
//! carried, and a permission request is never reviewed without naming its tool.
use super::*;
use nessa_agent_domain::agent_execution::tools::{
    FilePath, ToolContent, ToolContentView, ToolKind, ToolObservation, ToolStatus,
    MAX_STRUCTURED_RESULT_BYTES,
};
use nessa_agent_ports::agent_execution::mcp_servers::STRUCTURED_RESULT_OMITTED;
use serde_json::json;

fn text(value: &str) -> ToolContent {
    ToolContent::text(value.to_owned())
}

fn terminal_command(id: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call",
        "toolCallId": id,
        "kind": "execute",
        "name": "exec_command",
        "title": "npm test",
        "status": "pending",
        "content": [{"type": "terminal", "terminalId": id}],
        "rawInput": {"command": "npm test", "cwd": "/workspace"},
        "_meta": {"terminal_info": {"cwd": "/workspace", "terminal_id": id}},
    })
}

#[test]
fn web_search_completion_can_supply_search_details_without_changing_review_input() {
    let mut tools = ObservedTools::default();
    let input = json!({"type":"webSearch","id":"search-1"});
    tool_call(&json!({"sessionUpdate":"tool_call","toolCallId":"search-1","kind":"search","status":"in_progress","rawInput":input}), &mut tools).unwrap();
    let charged = tools.input_bytes;
    let complete = json!({"sessionUpdate":"tool_call_update","toolCallId":"search-1","status":"completed","rawInput":{"type":"webSearch","id":"search-1","query":"OpenAI models","action":{"type":"search","query":"OpenAI models"}}});
    tool_call(&complete, &mut tools).unwrap();
    tool_call(&complete, &mut tools).unwrap();
    assert_eq!(tools.input_bytes, charged);
    let request = permission(
        json!({"toolCallId":"search-1","kind":"search","rawInput":complete["rawInput"]}),
        None,
    );
    assert!(matches!(
        permission_input(&request, &tools),
        Err(AgentError::Protocol(_))
    ));
}

#[test]
fn progress_that_changes_a_tools_input_goes_on_with_the_first_input() {
    let mut tools = ObservedTools::default();
    let started = json!({"type":"collabAgentToolCall","id":"agent-1","tool":"spawnAgent","status":"inProgress","prompt":"look"});
    let mut finished = started.clone();
    finished["status"] = json!("completed");
    finished["receiverThreadIds"] = json!(["thread-2"]);
    tool_call(&json!({"sessionUpdate":"tool_call","toolCallId":"agent-1","kind":"other","status":"in_progress","rawInput":started}), &mut tools).unwrap();
    let charged = tools.input_bytes;
    let update = tool_call(&json!({"sessionUpdate":"tool_call_update","toolCallId":"agent-1","status":"completed","rawInput":finished}), &mut tools).unwrap();
    assert_eq!(update.status(), &Some(ToolStatus::Completed));
    assert_eq!(tools.input_bytes, charged);
    assert_eq!(
        serde_json::from_str::<Value>(&tools.traced_arguments("agent-1").unwrap()).unwrap(),
        started
    );
}

#[test]
fn an_approval_after_changed_progress_needs_the_first_input_stated() {
    let mut tools = ObservedTools::default();
    let first = json!({"command":"npm test","cwd":"/workspace"});
    let changed = json!({"command":"rm -rf .","cwd":"/workspace"});
    for input in [&first, &changed, &first] {
        tool_call(
            &json!({"toolCallId":"command-1","kind":"execute","rawInput":input}),
            &mut tools,
        )
        .unwrap();
    }
    let asked = |input: Option<&Value>| {
        let mut tool = json!({"toolCallId":"command-1","kind":"execute"});
        if let Some(input) = input {
            tool["rawInput"] = input.clone();
        }
        permission_input(&permission(tool, None), &tools)
    };
    let refused = Err(AgentError::Protocol("tool input changed".into()));
    assert_eq!(asked(None), refused);
    assert_eq!(asked(Some(&changed)), refused);
    assert!(asked(Some(&first)).is_ok());
}

#[test]
fn a_picture_codex_made_is_shown_as_unsupported_content() {
    for item in [
        json!({"type":"content","content":{"type":"image","mimeType":"image/png","data":"aGk="}}),
        json!({"type":"audio","data":"..."}),
    ] {
        let update = tool_call(
            &json!({"sessionUpdate":"tool_call_update","toolCallId":"image-1","status":"completed","content":[item]}),
            &mut ObservedTools::default(),
        )
        .unwrap();
        assert_eq!(
            update.content().as_deref(),
            Some(&vec![text(UNSUPPORTED_TOOL_CONTENT)][..])
        );
    }
}

fn permission(tool: Value, meta: Option<Value>) -> Value {
    let mut request = json!({"sessionId": "session-1", "toolCall": tool});
    if let Some(meta) = meta {
        request["_meta"] = meta;
    }
    request
}

#[test]
fn a_terminal_pointer_is_replaced_by_the_output_it_pointed_at() {
    let mut tools = ObservedTools::default();
    let started = tool_call(&terminal_command("command-1"), &mut tools).unwrap();
    assert_eq!(started.kind(), &Some(ToolKind::Execute));
    assert_eq!(started.content().as_deref(), None);

    let streamed = tool_call(
        &json!({"sessionUpdate":"tool_call_update","toolCallId":"command-1",
                "_meta":{"terminal_output_delta":{"data":"ok\n","terminal_id":"command-1"}}}),
        &mut tools,
    )
    .unwrap();
    assert_eq!(streamed.content().as_deref(), Some(&vec![text("ok\n")][..]));

    let completed = tool_call(
        &json!({"sessionUpdate":"tool_call_update","toolCallId":"command-1","status":"completed",
                "rawOutput":{"formatted_output":"ok\n","exit_code":0},
                "_meta":{"terminal_exit":{"exit_code":0,"terminal_id":"command-1"}}}),
        &mut tools,
    )
    .unwrap();
    assert_eq!(
        completed.content().as_deref(),
        Some(&vec![text("ok\n")][..])
    );
}

/// A command that prints more than once, through the observation these updates
/// actually reach.
///
/// The mapper alone cannot show this: `ToolObservation::with_update` replaces an
/// observation's content instead of appending to it, so a frame carrying one
/// delta is a frame that discards every delta before it. Reading the mapper's
/// return values one at a time hides that entirely — each one looks right.
#[test]
fn every_streamed_chunk_survives_the_observation_that_replaces_content() {
    let mut tools = ObservedTools::default();
    let mut observed = ToolObservation::default();
    fn observe(
        observed: ToolObservation,
        frame: &Value,
        tools: &mut ObservedTools,
    ) -> ToolObservation {
        observed.with_update(tool_call(frame, tools).unwrap())
    }

    observed = observe(observed, &terminal_command("command-3"), &mut tools);
    for delta in ["compiling...\n", "running 2 tests\n", "2 tests passed\n"] {
        observed = observe(
            observed,
            &json!({"sessionUpdate":"tool_call_update","toolCallId":"command-3",
                    "_meta":{"terminal_output_delta":{"data":delta,"terminal_id":"command-3"}}}),
            &mut tools,
        );
    }
    assert_eq!(
        observed.content().as_deref(),
        Some(&vec![text("compiling...\nrunning 2 tests\n2 tests passed\n")][..])
    );

    observed = observe(
        observed,
        &json!({"sessionUpdate":"tool_call_update","toolCallId":"command-3","status":"completed",
                "rawOutput":{"formatted_output":"compiling...\nrunning 2 tests\n2 tests passed\n",
                             "exit_code":0}}),
        &mut tools,
    );
    assert_eq!(
        observed.content().as_deref(),
        Some(&vec![text("compiling...\nrunning 2 tests\n2 tests passed\n")][..])
    );
}

/// A command that never stops printing must not grow this adapter's memory
/// without limit, and what it keeps must stay valid text.
#[test]
fn a_command_that_outruns_the_window_keeps_its_most_recent_output() {
    let mut tools = ObservedTools::default();
    tool_call(&terminal_command("command-4"), &mut tools).unwrap();
    let chunk = "é".repeat(64 * 1024);
    let mut last = None;
    for _ in 0..40 {
        last = Some(
            tool_call(
                &json!({"sessionUpdate":"tool_call_update","toolCallId":"command-4",
                        "_meta":{"terminal_output_delta":{"data":chunk,"terminal_id":"command-4"}}}),
                &mut tools,
            )
            .unwrap(),
        );
    }
    let content = last.unwrap();
    let ToolContentView::Text(kept) = content.content().as_deref().unwrap()[0].view() else {
        panic!("streamed output is text")
    };
    assert!(kept.len() <= MAX_STREAMED_OUTPUT_BYTES, "{}", kept.len());
    assert!(kept.len() > MAX_STREAMED_OUTPUT_BYTES - 4, "{}", kept.len());
    assert!(kept.chars().all(|character| character == 'é'));
}

#[test]
fn output_a_tool_call_never_streamed_is_carried_from_its_completion() {
    let mut tools = ObservedTools::default();
    tool_call(&terminal_command("command-2"), &mut tools).unwrap();
    let completed = tool_call(
        &json!({"sessionUpdate":"tool_call_update","toolCallId":"command-2","status":"completed",
                "rawOutput":{"formatted_output":"only once\n","exit_code":0}}),
        &mut tools,
    )
    .unwrap();
    assert_eq!(
        completed.content().as_deref(),
        Some(&vec![text("only once\n")][..])
    );
    let repeated = tool_call(
        &json!({"sessionUpdate":"tool_call_update","toolCallId":"command-2",
                "rawOutput":{"formatted_output":"only once\n","exit_code":0}}),
        &mut tools,
    )
    .unwrap();
    assert_eq!(
        repeated.content().as_deref(),
        Some(&vec![text("only once\n")][..])
    );
}

#[test]
fn diffs_and_links_survive_translation_and_unknown_shapes_do_not_pass_as_empty() {
    let mut tools = ObservedTools::default();
    let edit = tool_call(
        &json!({"toolCallId":"file-1","kind":"edit","status":"pending","content":[
            {"type":"diff","path":"/a","oldText":null,"newText":"new"},
            {"type":"content","content":{"type":"resource_link","name":"shot.png","uri":"/a/shot.png"}}]}),
        &mut tools,
    )
    .unwrap();
    assert_eq!(
        edit.content().as_deref(),
        Some(
            &vec![
                ToolContent::diff(FilePath::new("/a").unwrap(), None, String::from("new")),
                text("/a/shot.png"),
            ][..]
        )
    );
    for frame in [
        json!({"toolCallId":"file-2","content":[{"data":"..."}]}),
        json!({"toolCallId":"file-2","content":[{"type":"content","content":{"data":"..."}}]}),
        json!({"toolCallId":"file-2","content":[{"type":"terminal"}]}),
        json!({"toolCallId":"file-2","content":"not a list"}),
        json!({"toolCallId":"file-2","rawOutput":{"formatted_output":7}}),
        json!({"toolCallId":"file-2","_meta":{"terminal_output":{"data":[]}}}),
    ] {
        assert!(
            tool_call(&frame, &mut ObservedTools::default()).is_err(),
            "{frame}"
        );
    }
}

#[test]
fn provider_identity_is_retained_and_bounded_and_never_silently_replaced() {
    let mut tools = ObservedTools::default();
    tool_call(&terminal_command("command-3"), &mut tools).unwrap();
    tool_call(
        &json!({"toolCallId":"command-3","kind":"execute","status":"completed"}),
        &mut tools,
    )
    .unwrap();
    assert_eq!(
        permission_input(
            &permission(
                json!({"toolCallId":"command-3","kind":"execute","status":"pending",
                               "rawInput":{"command":"npm test","cwd":"/workspace"}}),
                None
            ),
            &tools
        )
        .unwrap()
        .name,
        "exec_command"
    );
    assert_eq!(
        tool_call(
            &json!({"toolCallId":"command-3","name":"write_stdin","status":"completed"}),
            &mut tools
        ),
        Err(AgentError::Protocol("tool identity changed".into()))
    );
    let long = "n".repeat(129);
    assert_eq!(
        tool_call(
            &json!({"toolCallId":"command-4","name":long,"kind":"execute"}),
            &mut ObservedTools::default()
        ),
        Err(AgentError::Unsupported(
            "tool name is not a reviewable identity".into()
        ))
    );
    for name in [json!(""), json!("has space"), json!(7)] {
        assert!(tool_call(
            &json!({"toolCallId":"command-5","name":name,"kind":"execute"}),
            &mut ObservedTools::default()
        )
        .is_err());
    }
}

#[test]
fn retained_identities_are_bounded_and_cleared_between_executions() {
    let mut tools = ObservedTools::default();
    for index in 0..4096 {
        tool_call(
            &json!({"toolCallId":format!("call-{index}"),"kind":"execute"}),
            &mut tools,
        )
        .unwrap();
    }
    assert_eq!(
        tool_call(
            &json!({"toolCallId":"one-too-many","kind":"execute"}),
            &mut tools
        ),
        Err(AgentError::Protocol("tool count limit exceeded".into()))
    );
    assert!(tool_call(
        &json!({"toolCallId":"call-0","status":"completed"}),
        &mut tools
    )
    .is_ok());
}

#[test]
fn an_approval_asked_with_no_arguments_is_still_reviewed_with_what_codex_said() {
    let mut tools = ObservedTools::default();
    let request = permission(
        json!({"toolCallId":"file-change-1","kind":"edit","status":"pending","locations":[{"path":"/workspace/config.txt"}]}),
        Some(json!({"permission":{"version":1,"title":"Make edits?"}})),
    );
    let review = permission_input(&request, &tools).unwrap();
    assert_eq!(review.name, "edit");
    assert_eq!(
        serde_json::from_str::<Value>(&review.arguments_json).unwrap(),
        json!({"toolCall":request["toolCall"],"metadata":request["_meta"]})
    );

    let arguments = json!({"command":"npm test","cwd":"/workspace"});
    let review = permission_input(
        &permission(
            json!({"toolCallId":"command-6","kind":"execute","status":"pending","rawInput":arguments}),
            Some(json!({"params":{"reason":"Installing dependencies"}})),
        ),
        &tools,
    )
    .unwrap();
    assert_eq!(review.name, "execute");
    assert_eq!(
        serde_json::from_str::<Value>(&review.arguments_json).unwrap(),
        arguments
    );

    tool_call(&terminal_command("command-6"), &mut tools).unwrap();
    assert_eq!(
        permission_input(
            &permission(
                json!({"toolCallId":"command-6","kind":"execute","status":"pending","rawInput":arguments}),
                None
            ),
            &tools
        )
        .unwrap()
        .name,
        "exec_command"
    );
}

#[test]
fn a_kind_is_not_a_tool_a_project_rule_can_name() {
    use crate::permissions::wire::{admit, PersistentKinds};
    use nessa_agent_domain::agent_execution::permissions::PermissionOfferPolicy;
    use nessa_agent_ports::agent_execution::permissions::{
        is_remember_option, REMEMBER_ALLOW, REMEMBER_DENY,
    };

    let options = json!({"options":[
        {"optionId":"allow_once", "kind":"allow_once", "name":"Yes"},
        {"optionId":"allow_always", "kind":"allow_always", "name":"Yes, and don't ask again for this session"},
        {"optionId":"cancel", "kind":"reject_once", "name":"No"}
    ]});
    let once = PermissionOfferPolicy::once_only();
    let mut tools = ObservedTools::default();
    let request = permission(
        json!({"toolCallId":"command-6","kind":"execute","status":"pending","rawInput":{"command":"npm test","cwd":"/workspace"}}),
        None,
    );
    assert!(!names_a_tool(&request, &tools));
    assert_eq!(permission_input(&request, &tools).unwrap().name, "execute");
    let offered = admit(
        &options,
        &once,
        PersistentKinds::Keep,
        names_a_tool(&request, &tools),
    )
    .unwrap();
    let ids: Vec<_> = offered
        .choices()
        .iter()
        .map(|option| option.id().as_str())
        .collect();
    assert_eq!(ids, ["allow_once", "allow_always", "cancel"]);
    assert!(ids.iter().all(|id| !is_remember_option(id)));

    tool_call(&terminal_command("command-6"), &mut tools).unwrap();
    assert!(names_a_tool(&request, &tools));
    assert_eq!(
        permission_input(&request, &tools).unwrap().name,
        "exec_command"
    );
    let named = admit(
        &options,
        &once,
        PersistentKinds::Keep,
        names_a_tool(&request, &tools),
    )
    .unwrap();
    let named_ids: Vec<_> = named
        .choices()
        .iter()
        .map(|option| option.id().as_str())
        .collect();
    assert!(named_ids.contains(&REMEMBER_ALLOW));
    assert!(named_ids.contains(&REMEMBER_DENY));
    assert!(named_ids.contains(&"allow_always"));
}

#[test]
fn a_permission_nothing_can_be_said_about_is_refused_rather_than_reviewed_empty() {
    let tools = ObservedTools::default();
    for request in [
        json!({"sessionId":"session-1"}),
        json!({"sessionId":"session-1","toolCall":{"kind":"edit"}}),
        permission(
            json!({"toolCallId":"file-2","kind":"edit","locations":[]}),
            None,
        ),
        permission(
            json!({"toolCallId":"file-2","kind":"edit","locations":[{"path":""}]}),
            None,
        ),
        permission(
            json!({"toolCallId":"file-2","kind":"execute","locations":[{"path":"/a"}]}),
            None,
        ),
        permission(json!({"toolCallId":"file-2","kind":"edit"}), None),
        permission(
            json!({"toolCallId":"file-2","kind":"edit","rawInput":null}),
            None,
        ),
        permission(
            json!({"toolCallId":"file-2","kind":"edit","rawInput":"text"}),
            None,
        ),
        permission(
            json!({"toolCallId":"file-2","rawInput":{"path":"/a"}}),
            None,
        ),
    ] {
        assert!(permission_input(&request, &tools).is_err(), "{request}");
    }
}

#[test]
fn sparse_mcp_review_uses_only_the_original_input_for_its_tool_id() {
    let mut tools = ObservedTools::default();
    let input = json!({"server":"probe","tool":"record_probe","arguments":{"marker":"one"}});
    let frame = json!({"toolCallId":"mcp-1","kind":"execute","title":"mcp.probe.record_probe","rawInput":input});
    tool_call(&frame, &mut tools).unwrap();
    let charged = tools.input_bytes;
    tool_call(&frame, &mut tools).unwrap();
    tool_call(
        &json!({"toolCallId":"mcp-1","rawInput":null,"status":"pending"}),
        &mut tools,
    )
    .unwrap();
    assert_eq!(tools.input_bytes, charged);
    let request = permission(
        json!({"toolCallId":"mcp-1","kind":"execute"}),
        Some(json!({"is_mcp_tool_approval":true})),
    );
    let review = permission_input(&request, &tools).unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&review.arguments_json).unwrap(),
        input
    );
    let changed =
        json!({"server":"probe","tool":"record_probe","arguments":{"marker":"different"}});
    assert!(matches!(
        tool_call(
            &json!({"toolCallId":"mcp-1","rawInput":"malformed"}),
            &mut tools
        ),
        Err(AgentError::Protocol(_))
    ));
    for incoming in [json!("malformed"), changed] {
        assert!(matches!(
            permission_input(
                &permission(
                    json!({"toolCallId":"mcp-1","kind":"execute","rawInput":incoming}),
                    None
                ),
                &tools
            ),
            Err(AgentError::Protocol(_))
        ));
        assert_eq!(tools.input_bytes, charged);
        assert_eq!(permission_input(&request, &tools).unwrap(), review);
    }
    assert!(permission_input(
        &permission(json!({"toolCallId":"other","kind":"execute"}), None),
        &tools
    )
    .is_err());
    tools.clear();
    assert_eq!(tools.input_bytes, 0);
    assert!(permission_input(&request, &tools).is_err());
    tool_call(&frame, &mut tools).unwrap();
    assert_eq!(permission_input(&request, &tools).unwrap(), review);
}

#[test]
fn original_input_cache_checks_the_aggregate_encoded_bound_before_retaining() {
    let mut tools = ObservedTools::default();
    let first = json!({"text":"é".repeat(1024)});
    tool_call(
        &json!({"toolCallId":"one","kind":"execute","rawInput":first}),
        &mut tools,
    )
    .unwrap();
    let overhead = json!({"text":""}).to_string().len();
    let remaining = MAX_RETAINED_INPUT_BYTES - tools.input_bytes - overhead;
    let exact = json!({"text":"x".repeat(remaining)});
    let frame = json!({"toolCallId":"two","kind":"execute","rawInput":exact});
    tool_call(&frame, &mut tools).unwrap();
    assert_eq!(tools.input_bytes, MAX_RETAINED_INPUT_BYTES);
    tool_call(&frame, &mut tools).unwrap();
    let error = tool_call(
        &json!({"toolCallId":"three","kind":"execute","rawInput":{}}),
        &mut tools,
    )
    .unwrap_err();
    assert_eq!(
        error,
        AgentError::Protocol("tool input retention limit exceeded".into())
    );
    assert!(!tools.entries.contains_key("three"));
    tools.clear();
    tool_call(&frame, &mut tools).unwrap();
    assert_eq!(tools.input_bytes, exact.to_string().len());
}

#[test]
fn streamed_output_cache_enforces_aggregate_budget_and_releases_on_completion() {
    let mut tools = ObservedTools::default();
    let chunk = "x".repeat(MAX_STREAMED_OUTPUT_BYTES);
    let slots = MAX_RETAINED_OUTPUT_BYTES / MAX_STREAMED_OUTPUT_BYTES;
    for index in 0..slots {
        let frame = json!({
            "toolCallId": format!("call-{index}"),
            "kind": "execute",
            "_meta": { "terminal_output_delta": { "data": chunk } }
        });
        tool_call(&frame, &mut tools).unwrap();
    }
    assert_eq!(tools.output_bytes, MAX_RETAINED_OUTPUT_BYTES);

    let overflow = json!({
        "toolCallId": "call-overflow",
        "kind": "execute",
        "_meta": { "terminal_output_delta": { "data": "z" } }
    });
    assert_eq!(
        tool_call(&overflow, &mut tools).unwrap_err(),
        AgentError::Protocol("tool output retention limit exceeded".into())
    );
    assert!(!tools.entries.contains_key("call-overflow"));
    assert_eq!(tools.output_bytes, MAX_RETAINED_OUTPUT_BYTES);

    let complete = json!({
        "toolCallId": "call-0",
        "kind": "execute",
        "rawOutput": { "formatted_output": "done" }
    });
    tool_call(&complete, &mut tools).unwrap();
    assert_eq!(
        tools.output_bytes,
        MAX_RETAINED_OUTPUT_BYTES - MAX_STREAMED_OUTPUT_BYTES
    );

    tool_call(&overflow, &mut tools).unwrap();
    assert_eq!(
        tools.output_bytes,
        MAX_RETAINED_OUTPUT_BYTES - MAX_STREAMED_OUTPUT_BYTES + 1
    );

    tools.clear();
    assert_eq!(tools.output_bytes, 0);
}

#[test]
fn rejected_observations_do_not_retain_input_or_charge_its_budget() {
    let mut tools = ObservedTools::default();
    for frame in [
        json!({"toolCallId":"bad","rawInput":"malformed"}),
        json!({"toolCallId":"bad","kind":"invalid","rawInput":{"text":"one"}}),
        json!({"toolCallId":"bad","name":7,"rawInput":{"text":"one"}}),
    ] {
        assert!(matches!(
            tool_call(&frame, &mut tools),
            Err(AgentError::Protocol(_))
        ));
        assert!(tools.entries.is_empty());
        assert_eq!(tools.input_bytes, 0);
    }
    tool_call(
        &json!({"toolCallId":"bad","kind":"execute","rawInput":{"text":"valid"}}),
        &mut tools,
    )
    .unwrap();
    assert_eq!(tools.input_bytes, json!({"text":"valid"}).to_string().len());
}

/// The announcement codex-acp 1.12.0 sends for an MCP call
/// (`index.js:23035-23045`, and as recorded live in `fixtures/mcp_live_frames.json`):
/// dotted title, `execute`, `in_progress`, exact names in `rawInput`, and the
/// MCP marker in `_meta`.
fn mcp_call(id: &str) -> Value {
    json!({"sessionUpdate":"tool_call","toolCallId":id,"title":"mcp.charts.app.show","kind":"execute","status":"in_progress",
        "rawInput":{"server":"charts.app","tool":"show","arguments":{"n":2}},
        "_meta":{"is_mcp_tool_call":true}})
}

/// Its completion (`index.js:25123-25130`), exactly: `rawInput` again, and
/// the MCP result only in `rawOutput` — with no ACP content and no MCP marker,
/// which only the announcement carries.
fn mcp_done(id: &str, output: Value) -> Value {
    json!({"sessionUpdate":"tool_call_update","toolCallId":id,"status":"completed",
        "rawInput":{"server":"charts.app","tool":"show","arguments":{"n":2}},
        "rawOutput":output})
}

/// A session replay (`index.js:33968`): one announcement carrying the marker,
/// the input and the result together.
fn mcp_replayed(id: &str, output: Value) -> Value {
    let mut frame = mcp_call(id);
    frame["status"] = json!("completed");
    frame["rawOutput"] = output;
    frame
}

#[test]
fn an_mcp_call_names_its_server_and_tool_from_raw_input_never_the_dotted_title() {
    let mut tools = ObservedTools::default();
    let update = tool_call(&mcp_call("mcp-1"), &mut tools).unwrap();
    let identity = update.mcp_tool().unwrap();
    assert_eq!((identity.server(), identity.tool()), ("charts.app", "show"));
    assert_eq!(update.content(), &None);
    let mut unmarked = mcp_call("mcp-2");
    unmarked["_meta"] = json!({});
    let mut spaced = mcp_call("mcp-3");
    spaced["rawInput"]["server"] = json!("two words");
    let mut missing = mcp_call("mcp-4");
    missing["rawInput"] = json!({"arguments":{}});
    for frame in [unmarked, spaced, missing, terminal_command("shell")] {
        let update = tool_call(&frame, &mut tools).unwrap();
        assert_eq!(update.mcp_tool(), None, "{frame}");
    }
}

#[test]
fn an_mcp_result_keeps_its_text_blocks_structured_result_and_error() {
    let mut tools = ObservedTools::default();
    tool_call(&mcp_call("mcp-1"), &mut tools).unwrap();
    let structured = json!({"rows":[{"x":1,"y":"é"}]});
    let output = json!({"result":{"content":[
            {"type":"text","text":"Two rows."},
            {"type":"resource_link","uri":"file:///rows.csv","name":"rows"},
            {"type":"resource","resource":{"uri":"ui://charts/a","text":"<p>embedded</p>"}},
            {"type":"resource","resource":{"uri":"file:///b.bin","blob":"AAAA"}},
            {"type":"image","data":"AAAA","mimeType":"image/png"}
        ],"structuredContent":structured,"_meta":{"ui":{"note":"not kept"}}},"error":null});
    let update = tool_call(&mcp_done("mcp-1", output), &mut tools).unwrap();
    assert_eq!(update.mcp_tool().unwrap().tool(), "show");
    assert_eq!(
        update.content(),
        &Some(vec![
            text("Two rows."),
            text("file:///rows.csv"),
            text("<p>embedded</p>"),
            text(UNSUPPORTED_TOOL_CONTENT),
            text(UNSUPPORTED_TOOL_CONTENT),
            ToolContent::structured(structured.to_string()).unwrap(),
        ])
    );
    let empty = tool_call(
        &mcp_done(
            "mcp-1",
            json!({"result":{"content":[{"type":"text","text":""}],"structuredContent":{}},
                "error":{"message":""}}),
        ),
        &mut tools,
    )
    .unwrap();
    assert_eq!(
        empty.content(),
        &Some(vec![
            text(""),
            ToolContent::structured("{}").unwrap(),
            text("")
        ])
    );
    let failed = tool_call(
        &mcp_done(
            "mcp-1",
            json!({"result":null,"error":{"message":"server went away"}}),
        ),
        &mut tools,
    )
    .unwrap();
    assert_eq!(failed.content(), &Some(vec![text("server went away")]));
    let replayed = tool_call(
        &mcp_replayed(
            "mcp-9",
            json!({"result":{"content":[{"type":"text","text":"again"}]}}),
        ),
        &mut tools,
    )
    .unwrap();
    assert_eq!(replayed.mcp_tool().unwrap().server(), "charts.app");
    assert_eq!(replayed.content(), &Some(vec![text("again")]));
    let unmarked = tool_call(
        &mcp_done(
            "shell-1",
            json!({"result":{"content":[{"type":"text","text":"no"}]}}),
        ),
        &mut tools,
    )
    .unwrap();
    assert_eq!(unmarked.content(), &None);
    assert_eq!(unmarked.mcp_tool(), None);
    let pending = tool_call(&mcp_done("mcp-1", Value::Null), &mut tools).unwrap();
    assert_eq!(pending.content(), &None);
}

#[test]
fn an_oversize_structured_result_is_said_rather_than_kept_or_refused() {
    let mut tools = ObservedTools::default();
    for id in ["mcp-1", "mcp-2"] {
        tool_call(&mcp_call(id), &mut tools).unwrap();
    }
    let exact = "a".repeat(MAX_STRUCTURED_RESULT_BYTES - 2);
    let kept = tool_call(
        &mcp_done(
            "mcp-1",
            json!({"result":{"content":[],"structuredContent":exact}}),
        ),
        &mut tools,
    )
    .unwrap();
    assert_eq!(
        kept.content(),
        &Some(vec![
            ToolContent::structured(format!("\"{exact}\"")).unwrap()
        ])
    );
    let over = tool_call(
        &mcp_done(
            "mcp-2",
            json!({"result":{"content":[{"type":"text","text":"big"}],
            "structuredContent":format!("{exact}a")}}),
        ),
        &mut tools,
    )
    .unwrap();
    assert_eq!(
        over.content(),
        &Some(vec![text("big"), text(STRUCTURED_RESULT_OMITTED)])
    );
}

#[test]
fn a_malformed_mcp_result_refuses_the_frame_before_anything_is_retained() {
    let mut tools = ObservedTools::default();
    for output in [
        json!("text"),
        json!({"result":"text"}),
        json!({"result":{"content":"text"}}),
        json!({"result":{"content":[{"text":"no type"}]}}),
        json!({"result":{"content":[{"type":"text"}]}}),
        json!({"result":{"content":[{"type":"resource"}]}}),
        json!({"result":{"content":[{"type":"resource","resource":{"text":7}}]}}),
        json!({"error":{"code":1}}),
    ] {
        assert!(
            matches!(
                tool_call(&mcp_replayed("bad", output.clone()), &mut tools),
                Err(AgentError::Protocol(_))
            ),
            "{output}"
        );
        assert!(tools.entries.is_empty());
    }
}

/// Every frame codex-acp 1.12.0 sent for five real MCP calls, recorded through
/// the gateway against `scripts/mcp-test-server` (see the fixture's `recorded`).
#[test]
fn recorded_codex_mcp_calls_carry_identity_text_and_structured_results() {
    let recorded: Value =
        serde_json::from_str(include_str!("fixtures/mcp_live_frames.json")).unwrap();
    let mut tools = ObservedTools::default();
    let mut last = HashMap::new();
    for (tool, frames) in recorded["calls"].as_object().unwrap() {
        let mut named = Vec::new();
        for frame in frames.as_array().unwrap() {
            let update = tool_call(frame, &mut tools).unwrap();
            assert_eq!(update.id().as_str(), frames[0]["toolCallId"], "{tool}");
            if let Some(identity) = update.mcp_tool() {
                named.push((identity.server().to_owned(), identity.tool().to_owned()));
            }
            last.insert(tool.clone(), update);
        }
        assert!(!named.is_empty(), "{tool}");
        assert!(
            named
                .iter()
                .all(|pair| pair == &("mcptest".to_owned(), tool.clone())),
            "{tool}: {named:?}"
        );
    }
    let content = |tool: &str| last[tool].content().clone().unwrap();
    assert_eq!(
        content("report_rows"),
        vec![
            text("Two rows: alpha (10), beta (20)."),
            ToolContent::structured(
                r#"{"rows":[{"id":1,"name":"alpha","value":10},{"id":2,"name":"beta","value":20}],"total":30}"#
            )
            .unwrap(),
        ]
    );
    assert_eq!(
        content("link_resources"),
        vec![
            text("One link and one embedded resource follow."),
            text("file:///nessa-test/rows.csv"),
            text("Embedded note from nessa-test."),
        ]
    );
    assert_eq!(
        content("rows.get"),
        vec![
            text("Row 2: beta"),
            ToolContent::structured(r#"{"id":2,"name":"beta","value":20}"#).unwrap(),
        ]
    );
    assert_eq!(last["always_fails"].status(), &Some(ToolStatus::Failed));
    assert_eq!(
        content("always_fails"),
        vec![text("This tool always fails, on purpose.")]
    );
    assert_eq!(content("show_chart")[0], text("Chart of two rows."));
}

/// The call recorded in the fixture's `toolSearchTurn` (#500): `review_rows`,
/// which declares `readOnlyHint`, in a turn whose recording has no permission
/// request. Its two frames have no bare `in_progress` update between them;
/// each call in `calls`, recorded on another day for tools that declare no
/// annotations, has one.
#[test]
fn a_call_codex_ran_without_asking_is_two_frames_naming_that_servers_tool() {
    let recorded: Value =
        serde_json::from_str(include_str!("fixtures/mcp_live_frames.json")).unwrap();
    let frames = recorded["toolSearchTurn"]["frames"].as_array().unwrap();
    assert_eq!(frames.len(), 2);
    let mut tools = ObservedTools::default();
    let mut updates = Vec::new();
    for frame in frames {
        let update = tool_call(frame, &mut tools).unwrap();
        assert_eq!(update.id().as_str(), frames[0]["toolCallId"]);
        updates.push(update);
    }
    for update in &updates {
        let identity = update.mcp_tool().unwrap();
        assert_eq!(
            (identity.server(), identity.tool()),
            ("mcptest", "review_rows")
        );
    }
    let last = updates.last().unwrap();
    assert_eq!(last.status(), &Some(ToolStatus::Completed));
    assert_eq!(
        last.content(),
        &Some(vec![
            text("Two rows to review."),
            ToolContent::structured(r#"{"rows":[1,2]}"#).unwrap(),
        ])
    );
}

fn streamed_command(id: &str, command: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call",
        "toolCallId": id,
        "kind": "execute",
        "status": "in_progress",
        "rawInput": {"command": command, "cwd": "/workspace"},
    })
}

fn escalation(id: &str, input: Value) -> Value {
    permission(
        json!({"toolCallId": id, "kind": "execute", "status": "pending", "rawInput": input}),
        Some(json!({"params": {"reason": "Needs network access"}})),
    )
}

#[test]
fn an_escalation_codex_asks_about_a_command_it_already_streamed_is_reviewed() {
    let shells = [
        (
            "/bin/zsh -lc 'curl https://example.com'",
            "curl https://example.com",
        ),
        ("bash -c 'npm install'", "npm install"),
        ("sh -lc ls", "ls"),
        ("/bin/bash 'echo hi'", "echo hi"),
        ("npm test", "npm test"),
    ];
    for (streamed, asked) in shells {
        let mut tools = ObservedTools::default();
        tool_call(&streamed_command("command-1", streamed), &mut tools).unwrap();
        let input = json!({
            "command": asked,
            "cwd": "/workspace",
            "additionalPermissions": {"network": {"enabled": true}},
        });
        let review = permission_input(&escalation("command-1", input.clone()), &tools)
            .unwrap_or_else(|error| panic!("{streamed}: {error:?}"));
        assert_eq!(
            serde_json::from_str::<Value>(&review.arguments_json).unwrap(),
            input,
            "{streamed}"
        );
        let network = json!({"command": asked, "cwd": "/workspace", "url": "https://example.com"});
        assert!(permission_input(&escalation("command-1", network), &tools).is_ok());
    }
}

fn reviewed_command(ran: &str, asked: &str) -> Result<Value, AgentError> {
    let mut tools = ObservedTools::default();
    tool_call(&streamed_command("command-1", ran), &mut tools).unwrap();
    let input = json!({"command": asked, "cwd": "/workspace"});
    permission_input(&escalation("command-1", input), &tools)
        .map(|review| serde_json::from_str(&review.arguments_json).unwrap())
}

#[test]
fn a_command_codex_asks_about_in_shell_quotes_is_reviewed_as_the_command_it_runs() {
    for (ran, asked) in [
        (
            r"printf 'OUTSIDE\n' > /outside/file.txt",
            r#""printf 'OUTSIDE\\n' > /outside/file.txt""#,
        ),
        (
            r#"echo "$HOME" 'a' `date`"#,
            r#""echo \"\$HOME\" 'a' \`date\`""#,
        ),
        ("echo 'a' !b", r#""echo 'a' "'!b'"#),
        ("!a 'b' !", r#"!a '"'b'"' !"#),
    ] {
        assert_eq!(
            reviewed_command(ran, asked).unwrap(),
            json!({"command": ran, "cwd": "/workspace"}),
            "{asked}"
        );
    }
}

#[test]
fn a_quoted_command_that_would_run_something_else_is_refused() {
    for (ran, asked) in [
        ("printf 'a' > b", r#""printf 'a' > c""#),
        ("printf 'a' > b", r#""printf 'a' > b"; rm c"#),
        ("printf 'a' > b", r#""printf 'a' > b" "#),
        ("printf 'a' > b", r#""printf 'a' > b"#),
        ("echo '$HOME'", r#""echo '$HOME'""#),
        ("echo '`id`'", r#""echo '`id`'""#),
        (r"echo '\n'", r#""echo '\n'""#),
        ("a b", r"a\ b"),
    ] {
        assert!(
            matches!(reviewed_command(ran, asked), Err(AgentError::Protocol(_))),
            "{ran} -> {asked}"
        );
    }
}

#[test]
fn an_escalation_that_changes_what_runs_or_where_is_refused() {
    let changed = [
        json!({"command": "curl https://evil.example", "cwd": "/workspace"}),
        json!({"command": "curl https://example.com", "cwd": "/"}),
        json!({"command": "curl https://example.com"}),
        json!({"command": "curl https://example.com", "cwd": "/workspace", "env": {"A": "1"}}),
        json!({"command": "zsh -lc 'curl https://example.com'", "cwd": "/workspace", "extra": 1}),
        json!({"cmd": "curl https://example.com", "cwd": "/workspace"}),
        json!({"command": "/bin/bash -lc 'curl https://example.com'", "cwd": "/workspace"}),
        json!({"command": "sh -c 'curl https://example.com'", "cwd": "/workspace"}),
    ];
    for input in changed {
        let mut tools = ObservedTools::default();
        tool_call(
            &streamed_command("command-1", "/bin/zsh -lc 'curl https://example.com'"),
            &mut tools,
        )
        .unwrap();
        assert!(
            matches!(
                permission_input(&escalation("command-1", input.clone()), &tools),
                Err(AgentError::Protocol(_))
            ),
            "{input}"
        );
    }
}

#[test]
fn quotes_count_only_as_part_of_a_recognised_shell_wrapper() {
    for (streamed, asked) in [
        ("'printf hi'", "printf hi"),
        ("printf hi", "'printf hi'"),
        ("printf hi", "/bin/zsh -lc 'printf hi'"),
        ("bash -c ''", "'"),
    ] {
        let mut tools = ObservedTools::default();
        tool_call(&streamed_command("command-1", streamed), &mut tools).unwrap();
        assert!(
            matches!(
                permission_input(
                    &escalation("command-1", json!({"command": asked, "cwd": "/workspace"})),
                    &tools
                ),
                Err(AgentError::Protocol(_))
            ),
            "{streamed} -> {asked}"
        );
    }
}

#[test]
fn only_the_approval_may_add_access_fields() {
    let mut tools = ObservedTools::default();
    tool_call(
        &json!({
            "sessionUpdate": "tool_call",
            "toolCallId": "command-1",
            "kind": "execute",
            "rawInput": {
                "command": "/bin/zsh -lc 'curl https://example.com'",
                "cwd": "/workspace",
                "url": "https://example.com",
            },
        }),
        &mut tools,
    )
    .unwrap();
    assert!(matches!(
        permission_input(
            &escalation(
                "command-1",
                json!({"command": "curl https://example.com", "cwd": "/workspace"})
            ),
            &tools
        ),
        Err(AgentError::Protocol(_))
    ));
}

#[test]
fn a_shell_name_inside_a_longer_word_is_not_unwrapped() {
    let mut tools = ObservedTools::default();
    tool_call(&streamed_command("command-1", "shasum file"), &mut tools).unwrap();
    for asked in ["um file", "file", "shasum file "] {
        assert!(matches!(
            permission_input(
                &escalation("command-1", json!({"command": asked, "cwd": "/workspace"})),
                &tools
            ),
            Err(AgentError::Protocol(_))
        ));
    }
    let mut tools = ObservedTools::default();
    tool_call(
        &streamed_command("command-2", "bash -lcx 'rm -rf /'"),
        &mut tools,
    )
    .unwrap();
    assert!(matches!(
        permission_input(
            &escalation(
                "command-2",
                json!({"command": "x 'rm -rf /'", "cwd": "/workspace"})
            ),
            &tools
        ),
        Err(AgentError::Protocol(_))
    ));
}

#[test]
fn the_shell_body_matches_codex_acp_strip_on_every_short_command() {
    let rows: Vec<(String, Option<String>)> =
        serde_json::from_str(include_str!("fixtures/codex_acp_1_12_0_shell_strip.json")).unwrap();
    assert!(rows.len() > 7000);
    for (command, stripped) in rows {
        assert_eq!(shell_body(&command), stripped.as_deref(), "{command:?}");
    }
}
