use super::*;

#[test]
fn the_five_browser_tools_are_listed() {
    let server = ConversationTools::new(std::sync::Arc::new(
        nessa_types::agents::AgentRegistry::compiled(),
    ));
    let tools = server.tools();
    let names: Vec<&str> = tools
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    for name in [
        "browser_navigate",
        "browser_act",
        "browser_tabs",
        "browser_read",
        "browser_screenshot",
    ] {
        assert!(names.contains(&name), "{name}");
    }
    for tool in server.tools() {
        let Some(name) = tool["name"].as_str() else {
            continue;
        };
        if matches!(name, "browser_tabs" | "browser_read" | "browser_screenshot") {
            assert_eq!(tool["annotations"]["readOnlyHint"], true);
        }
        if name.starts_with("browser_") {
            assert_eq!(tool["inputSchema"]["additionalProperties"], false);
        }
    }
}

use nessa_conversation::application::Device;
use nessa_session_view::view::{
    AskEffort, AskUndo, OwnerAsk, MAX_ASK_BACKGROUND_BYTES, MAX_ASK_CHOICE_DETAIL_BYTES,
    MAX_ASK_DETAIL_BYTES, MAX_ASK_LABEL_BYTES, MAX_ASK_STEPS, MAX_ASK_STEP_BYTES,
};
use serde_json::Map;

#[test]
fn a_directory_read_or_list_of_any_supported_size_comes_back_in_pages_that_fit() {
    for text in [
        "a".repeat(40 * 1024),
        "\\".repeat(MAX_ANSWER_BYTES),
        "é\u{1}".repeat(20_000),
        String::new(),
    ] {
        let (mut offset, mut read, mut pages) = (0, String::new(), 0);
        loop {
            let page = read_page(&text, offset).expect("page");
            assert!(fits(&page), "every page fits one answer");
            assert_eq!(page["bytes"], text.len());
            read.push_str(page["content"].as_str().unwrap());
            pages += 1;
            match page["next"].as_u64() {
                Some(next) => offset = next as usize,
                None => break,
            }
        }
        assert_eq!(read, text, "the pages make the whole file");
        assert!(pages <= text.len() / 1024 + 1);
    }
    assert_eq!(read_page("é", 1).unwrap_err(), "bad_offset");
    assert_eq!(read_page("é", 3).unwrap_err(), "bad_offset");

    let entries: Vec<nessa_conversation::application::DirectoryEntry> = (0..1000)
        .map(|index| nessa_conversation::application::DirectoryEntry {
            name: format!("{index:04}-{}", "\"".repeat(60)),
            directory: false,
            file: true,
        })
        .collect();
    let (mut after, mut listed) = (None::<String>, Vec::new());
    loop {
        let page = listed_page(&entries, after.as_deref());
        assert!(fits(&page), "every page fits one answer");
        for entry in page["entries"].as_array().unwrap() {
            listed.push(entry["name"].as_str().unwrap().to_owned());
        }
        match page["after"].as_str() {
            Some(next) => after = Some(next.to_owned()),
            None => break,
        }
    }
    let names: Vec<String> = entries.iter().map(|entry| entry.name.clone()).collect();
    assert_eq!(listed, names, "the pages list every entry once, in order");
}

#[test]
fn past_the_thread_limit_the_agent_is_told_to_wait_in_its_own_turn() {
    let server = ConversationTools::new(std::sync::Arc::new(
        nessa_types::agents::AgentRegistry::compiled(),
    ));
    let tools = server.tools();
    let description = |name: &str| {
        tools
            .iter()
            .find(|tool| tool["name"] == name)
            .and_then(|tool| tool["description"].as_str())
            .unwrap_or_else(|| panic!("{name}"))
            .to_owned()
    };
    let catalog = server.skills().expect("skills");
    let workflows = catalog
        .list_resources()
        .into_iter()
        .find(|resource| resource.0.ends_with("references/workflows.md"))
        .and_then(|resource| catalog.read_resource(resource.0))
        .map(|(_, _, bytes)| String::from_utf8(bytes.to_vec()).expect("utf-8"))
        .expect("workflows.md");
    let create = description("create_thread");
    let send = description("send_message");
    let subscribe = description("subscribe");
    for text in [&create, THREAD_LIMIT, &workflows] {
        assert!(text.contains("not yet given work"), "{text}");
        assert!(text.contains("executionId"), "{text}");
        assert!(text.contains("close"), "{text}");
    }
    for text in [&create, THREAD_LIMIT, &workflows, &send, &subscribe] {
        assert!(text.contains("turn a report starts"), "{text}");
        assert!(!text.contains("wakes you to create"), "{text}");
    }
    assert!(workflows.contains("In the chat that leads a project it can also `send_message`"));
}

#[test]
fn the_largest_directory_write_fits_one_built_in_message() {
    let tools = ConversationTools::new(std::sync::Arc::new(
        nessa_types::agents::AgentRegistry::compiled(),
    ))
    .tools();
    let write = tools
        .iter()
        .find(|tool| tool["name"] == "directory_write")
        .expect("directory_write");
    let longest = |field: &str| {
        let length = write["inputSchema"]["properties"][field]["maxLength"]
            .as_u64()
            .expect("maxLength") as usize;
        "\\ud83d\\ude00".repeat(length)
    };
    let line = format!(
        r#"{{"jsonrpc":"2.0","id":"{id}","method":"tools/call","params":{{"name":"directory_write","arguments":{{"path":"{path}","content":"{content}"}},"_meta":{{"progressToken":"{id}"}}}}}}"#,
        id = "i".repeat(256),
        path = longest("path"),
        content = longest("content"),
    );
    let parsed: Value = serde_json::from_str(&line).expect("one JSON message");
    assert_eq!(
        parsed["params"]["arguments"]["content"]
            .as_str()
            .unwrap()
            .chars()
            .count(),
        MAX_DIRECTORY_WRITE_BYTES
    );
    assert!(
        line.len() < nessa_mcp_servers::application::MAX_BUILT_IN_LINE_BYTES,
        "a write its schema admits ends the connection"
    );
}

#[test]
fn a_read_turn_answer_cuts_context_first_and_keeps_the_start_whole() {
    let thread = ConversationId::new("00000000-0000-4000-8000-000000000001").expect("id");
    let reading = |execution: &str, origin: TurnOrigin, said: String| TurnReading {
        thread: thread.clone(),
        execution: execution.into(),
        origin,
        said,
    };
    let mut turns: Vec<TurnReading> = (0..7)
        .map(|hop| {
            reading(
                &format!("relay-{hop}"),
                TurnOrigin::Agent {
                    thread: "00000000-0000-4000-8000-000000000001".into(),
                    execution: format!("relay-{}", hop + 1),
                },
                "\u{1}".repeat(4 * 1024),
            )
        })
        .collect();
    turns.push(reading(
        "start",
        TurnOrigin::Person {
            device: Device::Phone,
        },
        "close it".into(),
    ));
    let chain = TurnChain {
        turns,
        end: ChainEnd::Start,
        earlier: (0..4)
            .map(|at| {
                reading(
                    &format!("earlier-{at}"),
                    TurnOrigin::Person {
                        device: Device::Computer,
                    },
                    "\"".repeat(8 * 1024),
                )
            })
            .collect(),
    };
    let answer = turn_chain(&chain);
    assert!(fits(&answer), "the answer fits");
    let turns = answer["turns"].as_array().expect("turns");
    assert_eq!(turns.len(), 8, "every turn is listed");
    let start = turns.last().expect("start");
    assert_eq!(start["said"], "close it", "the start's words are whole");
    assert!(start.get("saidCut").is_none());
    assert_eq!(answer["startedBy"], "person");
    let earlier = answer["earlier"].as_array().expect("earlier");
    assert_eq!(earlier.len(), 4, "every earlier message is still named");
    assert!(earlier.iter().all(|entry| entry["saidCut"] == true));
}

#[tokio::test(start_paused = true)]
async fn an_end_not_yet_readable_is_looked_for_again_until_it_is() {
    let mut looks = TurnLooks::default();
    assert!(looks.due(false), "the first look is at once");
    looks.missed(false, true);
    assert!(!looks.due(false), "a turn still running waits for a sign");
    tokio::time::advance(LOOK_RETRY * 3).await;
    assert!(!looks.due(false), "and only for a sign");
    assert!(looks.due(true));
    looks.missed(true, true);
    assert!(!looks.due(false), "a settling end is not hammered");
    tokio::time::advance(LOOK_RETRY).await;
    assert!(looks.due(false), "but looked for again with no new sign");
    looks.missed(false, true);
    tokio::time::advance(LOOK_RETRY).await;
    assert!(looks.due(false), "until it has settled");

    let mut looks = TurnLooks::default();
    looks.missed(false, false);
    assert!(!looks.due(false));
    tokio::time::advance(LOOK_RETRY).await;
    assert!(looks.due(false), "an unreadable history is asked again");
    looks.missed(false, true);
    tokio::time::advance(LOOK_RETRY * 3).await;
    assert!(
        !looks.due(false),
        "once readable and running, it waits for a sign"
    );
}

#[test]
fn a_deadline_after_an_unreadable_look_is_unavailable_not_unfinished() {
    let (_stop, stop) = watch::channel(false);
    let target = thread("00000000-0000-4000-8000-000000000001").unwrap();
    let mut control = SubscriptionControl::new(stop, 1_000, Some("run".into()));
    control.idle(CommittedEventCursor::new(
        SessionId::new(target.to_string()).unwrap(),
        nessa_agent_ports::agent_execution::sessions::StreamIncarnation::new("incarnation")
            .unwrap(),
        0,
        None,
    ));
    control.unreadable = true;
    assert_eq!(
        control.finish(&target, SubscriptionEnd::Deadline),
        Err(code(ConversationError::Unavailable))
    );
    control.unreadable = false;
    let answer = control.finish(&target, SubscriptionEnd::Deadline).unwrap();
    assert_eq!(answer["turn"]["finished"], false);
}

#[test]
fn a_long_reply_is_cut_so_it_fits_as_written_in_the_answer() {
    for reply in [
        "x".repeat(40_000),
        "\n".repeat(40_000),
        "é\"".repeat(20_000),
    ] {
        let turn = turn_value("run", ("completed", Some(reply.clone())));
        let carried = turn["reply"].as_str().unwrap();
        assert!(
            serde_json::to_string(carried).unwrap().len() <= MAX_REPLY_BYTES + REPLY_CUT.len() * 2
        );
        assert!(carried.ends_with(REPLY_CUT));
        assert_eq!(turn["replyCut"], true);
        assert!(answer(json!({"turn": turn}))["isError"] == false);
    }
    let short = turn_value("run", ("completed", Some("hi".into())));
    assert_eq!(short["reply"], "hi");
    assert_eq!(short["replyCut"], false);
}

#[test]
fn published_tool_arguments_preserve_omission_and_reject_null_and_unpublished_values() {
    fn decode(tool: &str, arguments: Value) -> Result<(), String> {
        match tool {
            "create_thread" => parse::<Create>(arguments)?.access().map(|_| ()),
            "send_message" => parse::<Send>(arguments).map(|_| ()),
            "stop_thread" => parse::<Stop>(arguments).map(|_| ()),
            "subscribe" => parse::<Follow>(arguments).map(|_| ()),
            "read_window" | "project_rules" => parse::<Window>(arguments).map(|_| ()),
            "arrange_window" => parse::<Arrange>(arguments).map(|_| ()),
            "show_panel_tab" => parse::<PanelTab>(arguments).map(|_| ()),
            "open_thread" => parse::<OpenThread>(arguments).map(|_| ()),
            "focus_pane" | "close_pane" => parse::<Pane>(arguments).map(|_| ()),
            "close_thread" => parse::<Close>(arguments).map(|_| ()),
            "read_turn" => parse::<ReadTurn>(arguments).map(|_| ()),
            "ask_owner" => parse::<Ask>(arguments).map(|_| ()),
            "decision_screen" => parse::<decision_helper_tools::Screen>(arguments).map(|_| ()),
            "helper_read_project_context" => {
                parse::<decision_helper_tools::ReadContext>(arguments).map(|_| ())
            }
            "helper_read_chat" => parse::<decision_helper_tools::ReadChat>(arguments).map(|_| ()),
            "helper_list_project_artifacts" => {
                parse::<decision_helper_tools::ListArtifacts>(arguments).map(|_| ())
            }
            "helper_read_project_artifact" => {
                parse::<decision_helper_tools::ReadArtifact>(arguments).map(|_| ())
            }
            "helper_notes_edit" => parse::<decision_helper_tools::EditNotes>(arguments).map(|_| ()),
            "helper_propose_rule" => {
                parse::<decision_helper_tools::ProposeRule>(arguments).map(|_| ())
            }
            "request_access" => parse::<RequestAccess>(arguments)?.kept().map(|_| ()),
            "read_changes" => {
                parse::<super::super::change_tools::ReadChanges>(arguments).map(|_| ())
            }
            "set_change_guide" => {
                parse::<super::super::change_tools::SetGuide>(arguments).map(|_| ())
            }
            "linked_folder" => {
                parse::<super::super::linked_folder_tool::UseFolder>(arguments).map(|_| ())
            }
            "publish_page" => parse::<super::super::page_tools::PublishPage>(arguments).map(|_| ()),
            "publish_file" => parse::<Publish>(arguments).map(|_| ()),
            "edit_artifact" => {
                parse::<super::super::artifact_tools::EditArtifact>(arguments).map(|_| ())
            }
            "read_artifact" => {
                parse::<super::super::artifact_tools::ReadArtifact>(arguments).map(|_| ())
            }
            "show_investigation" => {
                super::super::investigation_tool::checked(arguments).map(|_| ())
            }
            "list_artifacts" => {
                parse::<super::super::artifact_tools::ListArtifacts>(arguments).map(|_| ())
            }
            "list_artifact_comments" => {
                parse::<super::super::artifact_tools::ListComments>(arguments).map(|_| ())
            }
            "reply_to_artifact_comment" => {
                parse::<super::super::artifact_tools::ReplyToComment>(arguments).map(|_| ())
            }
            "whoami" | "read_transcript" | "search_transcript" | "read_attachment" => {
                let source = thread("00000000-0000-4000-8000-000000000001")?;
                let mut arguments = arguments;
                super::super::transcript_tools::thread_named(tool, &mut arguments)?;
                super::super::transcript_tools::parse_args(tool, &source, arguments).map(|_| ())
            }
            "browser_navigate" => {
                parse::<super::super::browser_tools::NavigateArgs>(arguments).map(|_| ())
            }
            "browser_act" => parse::<super::super::browser_tools::ActArgs>(arguments).map(|_| ()),
            "browser_tabs" => parse::<super::super::browser_tools::TabsArgs>(arguments).map(|_| ()),
            "browser_read" => parse::<super::super::browser_tools::ReadArgs>(arguments).map(|_| ()),
            "browser_screenshot" => {
                parse::<super::super::browser_tools::ScreenshotArgs>(arguments).map(|_| ())
            }
            "directory_list" => parse::<DirectoryPath>(arguments).map(|_| ()),
            "directory_read" => parse::<DirectoryFile>(arguments).map(|_| ()),
            "directory_write" => parse::<DirectoryWrite>(arguments).map(|_| ()),
            "update_plan" => super::super::plan_tool::checked(arguments).map(|_| ()),
            "show_view" => super::super::view_tool::checked(arguments).map(|_| ()),
            "show_number" => super::super::view_tool::figure_checked(arguments).map(|_| ()),
            "set_timer" => super::super::view_tool::timer_checked(arguments).map(|_| ()),
            "post_message" => super::super::post_tool::checked(arguments).map(|_| ()),
            "read_field" | "type_text" | "show_card" | "click" | "look_at_screen" => {
                super::super::screen_tools::checked(tool, arguments)
                    .map(|_| ())
                    .map_err(|refusal| refusal.code)
            }
            "list_threads" => super::super::project_tools::checked(arguments).map(|_| ()),
            _ => panic!("uncovered published tool: {tool}"),
        }
    }
    fn sample(field: &str, shape: &Value) -> Value {
        let spot = |x, y| json!({"x": x, "y": y});
        match field {
            "marks" => json!([{"kind": "box", "from": spot(1, 1), "to": spot(9, 9)}]),
            "drawing" => {
                let points = [spot(1, 1), spot(9, 9)];
                let part = json!({"name": "a", "kind": "box", "color": "ink", "points": points});
                json!({"parts": [part], "steps": [{}]})
            }
            "viewId" | "artifactId" => json!("0123456789abcdef0123456789abcdef"),
            "trips" => json!({
                "title": "a",
                "rows": [{"line": "2", "color": "#ee352e", "text": "a"}],
                "source": "a",
            }),
            _ => example(shape),
        }
    }
    fn example(shape: &Value) -> Value {
        if let Some(value) = shape["enum"].as_array().and_then(|values| values.first()) {
            return value.clone();
        }
        match shape["type"].as_str() {
            Some("string") => json!("valid"),
            Some("boolean") => json!(true),
            Some("integer") => shape.get("minimum").cloned().unwrap_or(json!(0)),
            Some("array") => Value::Array(
                (0..shape["minItems"].as_u64().unwrap_or(1))
                    .map(|_| example(&shape["items"]))
                    .collect(),
            ),
            Some("object") => Value::Object(
                shape["required"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|field| {
                        let field = field.as_str().unwrap();
                        (field.to_owned(), example(&shape["properties"][field]))
                    })
                    .collect(),
            ),
            _ => panic!("uncovered published scalar: {shape}"),
        }
    }
    for tool in ConversationTools::new(std::sync::Arc::new(
        nessa_types::agents::AgentRegistry::compiled(),
    ))
    .tools()
    {
        let name = tool["name"].as_str().unwrap();
        if name == "show_view" {
            continue;
        }
        let schema = &tool["inputSchema"];
        let properties = schema["properties"].as_object().unwrap();
        let required = schema["required"].as_array().cloned().unwrap_or_default();
        let mut base = Map::new();
        for field in &required {
            let field = field.as_str().unwrap();
            base.insert(field.into(), example(&properties[field]));
        }
        assert!(decode(name, Value::Object(base.clone())).is_ok(), "{name}");
        if name == "show_number" {
            for field in ["viewId", "ifRevision"] {
                base.insert(field.into(), sample(field, &properties[field]));
            }
        }
        let positional = Value::Array(base.values().cloned().collect());
        for shape in [positional, Value::Null, json!("arguments")] {
            assert_eq!(
                decode(name, shape.clone()),
                Err("invalid_request".into()),
                "non-object {name}: {shape}"
            );
        }
        for (field, shape) in properties {
            let mut arguments = base.clone();
            arguments.insert(field.clone(), sample(field, shape));
            assert!(
                decode(name, Value::Object(arguments.clone())).is_ok(),
                "valid {name}.{field}"
            );
            let valid = sample(field, shape);
            let key = valid
                .as_str()
                .map_or_else(|| valid.to_string(), str::to_owned);
            arguments.insert(field.clone(), json!({ key: null }));
            assert_eq!(
                decode(name, Value::Object(arguments.clone())),
                Err("invalid_request".into()),
                "object-shaped {name}.{field}"
            );
            if shape.get("enum").is_some() {
                arguments.insert(field.clone(), json!("Not A Published Value"));
                assert_eq!(
                    decode(name, Value::Object(arguments.clone())),
                    Err("invalid_request".into()),
                    "unpublished {name}.{field}"
                );
            }
            arguments.insert(field.clone(), Value::Null);
            assert_eq!(
                decode(name, Value::Object(arguments.clone())),
                Err("invalid_request".into()),
                "null {name}.{field}"
            );
            arguments.remove(field);
            let half_a_change =
                name == "show_number" && ["viewId", "ifRevision"].contains(&field.as_str());
            assert_eq!(
                decode(name, Value::Object(arguments)).is_ok(),
                !half_a_change && !required.iter().any(|value| value.as_str() == Some(field)),
                "omitted {name}.{field}"
            );
        }
    }
}

#[test]
fn default_command_ids_are_stable_and_separate_source_operation_and_request() {
    let a = thread("00000000-0000-4000-8000-000000000001").unwrap();
    let b = thread("00000000-0000-4000-8000-000000000002").unwrap();
    assert_eq!(
        identity(&a, "request", "thread"),
        identity(&a, "request", "thread")
    );
    assert_ne!(
        identity(&a, "request", "thread"),
        identity(&b, "request", "thread")
    );
    assert_ne!(
        identity(&a, "request", "thread"),
        identity(&a, "request", "execution")
    );
    assert_ne!(
        identity(&a, "request", "thread"),
        identity(&a, "another", "thread")
    );
}

#[test]
fn an_ask_is_short_or_refused_with_what_to_fix() {
    let ask = |question: &str, labels: &[&str], recommended: u8, reason: &str| {
        parse::<Ask>(json!({
            "question": question,
            "choices": labels
                .iter()
                .map(|label| json!({"label": label, "consequence": "Then that happens."}))
                .collect::<Vec<_>>(),
            "recommended": recommended,
            "reason": reason,
        }))
        .unwrap()
        .kept()
    };
    let kept = ask(
        "  Ship the fix to Safari today?  ",
        &["Ship", "Wait"],
        0,
        "It passed.",
    )
    .unwrap();
    assert_eq!(kept.question, "Ship the fix to Safari today?");
    assert_eq!(kept.ask_id.len(), 32);
    let words = "word ".repeat(MAX_ASK_QUESTION_WORDS + 1);
    let refused = |result: Result<OwnerAsk, String>| result.unwrap_err();
    assert_eq!(
        refused(ask(&words, &["A", "B"], 0, "r")),
        "ask_question_too_long"
    );
    assert_eq!(
        refused(ask("", &["A", "B"], 0, "r")),
        "ask_question_too_long"
    );
    assert_eq!(refused(ask("Which?", &["A"], 0, "r")), "ask_choices");
    assert_eq!(
        refused(ask("Which?", &["A", "B", "C", "D", "E"], 0, "r")),
        "ask_choices"
    );
    assert_eq!(
        refused(ask("Which?", &["Same", "same"], 0, "r")),
        "ask_choices"
    );
    assert_eq!(
        refused(ask("Which?", &["A", "B"], 2, "r")),
        "ask_recommended"
    );
    assert_eq!(
        refused(ask("Which?", &["A", "B"], 0, &"long ".repeat(50))),
        "ask_line_too_long"
    );
    assert_eq!(
        refused(ask(
            "Which?",
            &[&"x".repeat(MAX_ASK_LABEL_BYTES + 1), "B"],
            0,
            "r"
        )),
        "ask_line_too_long"
    );
    assert_eq!(
        refused(ask("Which\nnow?", &["A", "B"], 0, "r")),
        "ask_not_one_line"
    );
}

#[test]
fn spec_dset_008_an_ask_lists_up_to_four_assumptions_with_their_basis() {
    use nessa_session_view::view::{AskAssumption, AssumptionBasis, MAX_ASK_ASSUMPTIONS};
    let ask = |assumptions: serde_json::Value| {
        let input = json!({
            "question": "Which cap?",
            "choices": [
                {"label": "Cap at 4", "consequence": "Panes stop at four."},
                {"label": "No cap", "consequence": "Panes split forever."},
            ],
            "recommended": 0,
            "reason": "Four fits a laptop.",
            "assumptions": assumptions,
        });
        parse::<Ask>(input).map_err(|_| "parse".to_owned())?.kept()
    };
    let kept = ask(json!([
        {"text": " Windows are laptop sized. ", "basis": "guess"},
        {"text": "The pane store caps nothing today.", "basis": "fact"},
    ]))
    .unwrap();
    assert_eq!(
        kept.assumptions,
        [
            AskAssumption {
                text: "Windows are laptop sized.".into(),
                basis: AssumptionBasis::Guess,
            },
            AskAssumption {
                text: "The pane store caps nothing today.".into(),
                basis: AssumptionBasis::Fact,
            },
        ]
    );
    let one = json!({"text": "a", "basis": "guess"});
    assert_eq!(
        ask(json!(vec![one.clone(); MAX_ASK_ASSUMPTIONS]))
            .unwrap()
            .assumptions
            .len(),
        MAX_ASK_ASSUMPTIONS
    );
    for refused in [
        json!(vec![one; MAX_ASK_ASSUMPTIONS + 1]),
        json!([{"text": "x".repeat(MAX_ASK_LINE_BYTES + 1), "basis": "guess"}]),
        json!([{"text": " ", "basis": "fact"}]),
    ] {
        assert_eq!(ask(refused).unwrap_err(), "ask_details");
    }
    assert_eq!(
        ask(json!([{"text": "one\ntwo", "basis": "guess"}])).unwrap_err(),
        "ask_not_one_line"
    );
    assert_eq!(
        ask(json!([{"text": "a", "basis": "rule"}])).unwrap_err(),
        "invalid_request"
    );
    assert_eq!(
        ask(json!([{"text": "a", "basis": "rule", "rule": {"id": "r-1", "rev": 2}}]))
            .unwrap()
            .assumptions,
        [AskAssumption {
            text: "a".into(),
            basis: AssumptionBasis::Rule {
                id: "r-1".into(),
                rev: 2,
            },
        }]
    );
    assert_eq!(
        ask(json!([{"text": "a", "basis": "hunch"}])).unwrap_err(),
        "parse"
    );
}

#[test]
fn an_ask_may_say_more_within_bounds() {
    let ask = |extra: serde_json::Value, choice: serde_json::Value| {
        let mut input = json!({
            "question": "Which cap?",
            "choices": [
                {"label": "Cap at 4", "consequence": "Panes stop at four."},
                {"label": "No cap", "consequence": "Panes split forever."},
            ],
            "recommended": 0,
            "reason": "Four fits a laptop.",
        });
        for (key, value) in extra.as_object().unwrap() {
            input[key] = value.clone();
        }
        for (key, value) in choice.as_object().unwrap() {
            input["choices"][0][key] = value.clone();
        }
        parse::<Ask>(input).map_err(|_| "parse".to_owned())?.kept()
    };
    let kept = ask(
        json!({"summary": " How many panes a window holds. ", "autoPick": "allowed"}),
        json!({"undo": "easy", "effort": "small", "pros": [" Fits "], "cons": ["Less room"]}),
    )
    .unwrap();
    assert_eq!(
        kept.summary.as_deref(),
        Some("How many panes a window holds.")
    );
    assert_eq!(kept.choices[0].pros, ["Fits"]);
    assert_eq!(kept.choices[0].undo, Some(AskUndo::Easy));
    assert_eq!(kept.choices[0].effort, Some(AskEffort::Small));
    assert_eq!(
        kept.auto_pick,
        Some(nessa_session_view::view::AutoPick::Allowed)
    );

    let plain = ask(json!({}), json!({})).unwrap();
    assert_eq!(plain.auto_pick, None);
    assert_eq!(
        ask(json!({"autoPick": "never"}), json!({"undo": "easy"}))
            .unwrap()
            .auto_pick,
        Some(nessa_session_view::view::AutoPick::Never)
    );

    let folder = ask(json!({}), json!({"undo": "easy", "picks": "folder"})).unwrap();
    assert_eq!(
        folder.choices[0].picks,
        Some(nessa_session_view::view::AskPick::Folder)
    );
    assert_eq!(folder.choices[1].picks, None);
    assert_eq!(
        ask(json!({}), json!({"picks": "file"})).unwrap_err(),
        "parse"
    );
    assert_eq!(
        ask(
            json!({"autoPick": "allowed"}),
            json!({"undo": "easy", "picks": "folder"})
        )
        .unwrap_err(),
        "ask_auto_pick"
    );

    for undo in [json!({}), json!({"undo": "costly"}), json!({"undo": "no"})] {
        assert_eq!(
            ask(json!({"autoPick": "allowed"}), undo).unwrap_err(),
            "ask_auto_pick"
        );
    }
    let long = "x".repeat(MAX_ASK_DETAIL_BYTES + 1);
    for (extra, choice) in [
        (json!({"summary": ""}), json!({})),
        (
            json!({"summary": "y".repeat(MAX_ASK_LINE_BYTES + 1)}),
            json!({}),
        ),
        (json!({}), json!({"pros": ["a", "b", "c"]})),
        (json!({}), json!({"cons": [long]})),
        (json!({}), json!({"cons": [" "]})),
    ] {
        assert_eq!(ask(extra, choice).unwrap_err(), "ask_details");
    }
    assert_eq!(
        ask(json!({}), json!({"pros": ["one\ntwo"]})).unwrap_err(),
        "ask_not_one_line"
    );
    let detailed = ask(
            json!({"background": " Found:\n\n- the flake\n", "steps": [" Ran it 120 times ", "Traced it"]}),
            json!({}),
        )
        .unwrap();
    assert_eq!(
        detailed.background.as_deref(),
        Some("Found:\n\n- the flake")
    );
    assert_eq!(detailed.steps, ["Ran it 120 times", "Traced it"]);
    assert_eq!(
        ask(json!({"steps": ["one\ntwo"]}), json!({})).unwrap_err(),
        "ask_not_one_line"
    );
    for extra in [
        json!({"background": " "}),
        json!({"background": "b".repeat(MAX_ASK_BACKGROUND_BYTES + 1)}),
        json!({"steps": vec!["s"; MAX_ASK_STEPS + 1]}),
        json!({"steps": ["s".repeat(MAX_ASK_STEP_BYTES + 1)]}),
        json!({"background": "\u{7}"}),
    ] {
        assert_eq!(ask(extra, json!({})).unwrap_err(), "ask_details");
    }
    let explained = ask(
        json!({}),
        json!({"detail": " Why:\n\n```mermaid\nflowchart LR\n  a --> b\n```\n"}),
    )
    .unwrap();
    assert_eq!(
        explained.choices[0].detail.as_deref(),
        Some("Why:\n\n```mermaid\nflowchart LR\n  a --> b\n```")
    );
    assert_eq!(ask(json!({}), json!({})).unwrap().choices[0].detail, None);
    for choice in [
        json!({"detail": " "}),
        json!({"detail": "d".repeat(MAX_ASK_CHOICE_DETAIL_BYTES + 1)}),
        json!({"detail": "\u{7}"}),
    ] {
        assert_eq!(ask(json!({}), choice).unwrap_err(), "ask_details");
    }
    let quotes = |count: usize| "\"".repeat(count);
    let whole = ask(
        json!({
            "background": quotes(MAX_ASK_BACKGROUND_BYTES),
            "steps": vec![quotes(MAX_ASK_STEP_BYTES); MAX_ASK_STEPS],
        }),
        json!({
            "consequence": quotes(MAX_ASK_LINE_BYTES),
            "pros": [quotes(MAX_ASK_DETAIL_BYTES), quotes(MAX_ASK_DETAIL_BYTES)],
            "cons": [quotes(MAX_ASK_DETAIL_BYTES), quotes(MAX_ASK_DETAIL_BYTES)],
        }),
    );
    assert!(
        whole.as_ref().err().map(String::as_str) == Some("ask_details"),
        "every part within its bound, the whole escaped past what is kept"
    );
    assert_eq!(
        ask(json!({}), json!({"undo": "maybe"})).unwrap_err(),
        "parse"
    );
    assert_eq!(
        ask(json!({"summary": null}), json!({})).unwrap_err(),
        "parse"
    );
}

#[test]
fn tool_schemas_and_parsing_expose_no_source_authority_or_permission_bypass() {
    let tools = ConversationTools::new(std::sync::Arc::new(
        nessa_types::agents::AgentRegistry::compiled(),
    ))
    .tools();
    assert_eq!(
        tools
            .iter()
            .map(|tool| tool["name"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "create_thread",
            "send_message",
            "subscribe",
            "stop_thread",
            "read_window",
            "arrange_window",
            "show_panel_tab",
            "open_thread",
            "focus_pane",
            "close_pane",
            "read_turn",
            "ask_owner",
            "project_rules",
            "decision_screen",
            "helper_read_project_context",
            "helper_read_chat",
            "helper_list_project_artifacts",
            "helper_read_project_artifact",
            "helper_notes_edit",
            "helper_propose_rule",
            "request_access",
            "publish_file",
            "directory_list",
            "directory_read",
            "directory_write",
            "close_thread",
            "update_plan",
            "post_message",
            "linked_folder",
            "list_threads",
            "show_view",
            "set_timer",
            "show_number",
            "read_field",
            "type_text",
            "show_card",
            "click",
            "look_at_screen",
            "read_changes",
            "set_change_guide",
            "list_artifacts",
            "read_artifact",
            "edit_artifact",
            "list_artifact_comments",
            "reply_to_artifact_comment",
            "show_investigation",
            "publish_page",
            "whoami",
            "read_transcript",
            "search_transcript",
            "read_attachment",
            "browser_navigate",
            "browser_act",
            "browser_tabs",
            "browser_read",
            "browser_screenshot",
        ]
    );
    let from_the_start: Vec<_> = tools
        .iter()
        .filter(|tool| tool["_meta"]["anthropic/alwaysLoad"] == true)
        .map(|tool| {
            let described = tool["description"].as_str().unwrap().chars().count();
            assert!(described <= 4_096, "Claude cuts what is longer");
            tool["name"].as_str().unwrap()
        })
        .collect();
    assert_eq!(
        from_the_start,
        [
            "ask_owner",
            "show_view",
            "set_timer",
            "show_number",
            "show_card",
            "look_at_screen"
        ]
    );
    for tool in tools {
        assert_eq!(tool["inputSchema"]["additionalProperties"], false);
    }
    assert!(parse::<Create>(json!({"ownerId":"other"})).is_err());
    assert!(parse::<Create>(json!({"approvalMode":"full"})).is_err());
    assert!(
        parse::<Send>(json!({"threadId":"target","message":"hello","mode":"unknown"})).is_err()
    );
    assert_eq!(
        parse::<Send>(json!({"threadId":"target","message":"hello"}))
            .unwrap()
            .mode
            .name(),
        "queued"
    );
    assert!(parse::<Send>(
        json!({"threadId":"target","message":"hello","sourceExecutionId":"forged"})
    )
    .is_err());
    assert!(parse::<Close>(json!({"threadId":"child"}))
        .unwrap()
        .thread_id
        .is_some());
    assert!(parse::<Close>(json!({"threadId":null})).is_err());
    assert!(parse::<ReadTurn>(json!({"threadId":"t"})).is_err());
    assert!(
        parse::<ReadTurn>(json!({"threadId":"t","executionId":"e","origin":"person"})).is_err()
    );
}

#[test]
fn spec_chatvideo_006_agent_told_of_video() {
    let tools = ConversationTools::new(std::sync::Arc::new(
        nessa_types::agents::AgentRegistry::compiled(),
    ))
    .tools();
    let publish = tools
        .iter()
        .find(|tool| tool["name"] == PUBLISH_FILE_TOOL)
        .unwrap();
    let told = publish["description"].as_str().unwrap();
    assert!(told.contains("a video as .mp4 (H.264 with yuv420p, AAC sound)"));
    assert!(told.contains("plays right in the chat"));
    assert!(told.contains("asks to be shown or explained something"));
}

#[test]
fn spec_outline_001_agent_told_how_to_write_an_outline() {
    let tools = ConversationTools::new(std::sync::Arc::new(
        nessa_types::agents::AgentRegistry::compiled(),
    ))
    .tools();
    let publish = tools
        .iter()
        .find(|tool| tool["name"] == PUBLISH_FILE_TOOL)
        .unwrap();
    let told = publish["description"].as_str().unwrap();
    assert!(told.contains("a ## line for each section"));
    assert!(told.contains("under its heading with edit_artifact, from top to bottom"));
    assert!(told.chars().count() <= 2_048, "Claude cuts what is longer");
}

#[test]
fn oversized_tool_results_fail_before_text_and_structured_content_are_duplicated() {
    let value = answer(json!({"value":"x".repeat(32*1024)}));
    assert_eq!(value["isError"], true);
    assert_eq!(value["structuredContent"]["error"], "tool_result_too_large");
    assert_eq!(answer(json!({"value":"small"}))["isError"], false);
}

#[test]
fn spec_apppane_006_read_window_names_an_apps_pane_by_app_and_view() {
    use nessa_types::app_identity::{AppViewId, ExtensionAppId};
    use nessa_workspace_windows::PublishedWindow;
    use nessa_workspace_windows::{
        AppViewRef, WindowArrangement, WindowColumn, WindowPane, WorkspaceWindow,
    };
    let app = AppViewRef::new(
        ExtensionAppId::new("notes").unwrap(),
        AppViewId::new("aside").unwrap(),
    );
    let window = WorkspaceWindow::new(
        WindowArrangement::Columns,
        true,
        true,
        WindowShowing::Panes,
        WindowPanel::new(false, vec![], None).unwrap(),
        vec![WindowColumn::new(
            100,
            vec![WindowPane::new(100, true, PaneContent::App(app)).unwrap()],
        )
        .unwrap()],
    )
    .unwrap();
    let reading = WindowReading {
        windows: vec![PublishedWindow {
            id: "7d9f2a4e-1b3c-4d5e-8f60-718293a4b5c6".into(),
            revision: 1,
            window: Arc::new(window),
        }],
        conversations: std::collections::HashMap::new(),
    };
    let me = ConversationId::new("0b3b8f0e-6f43-4a51-9d55-0e7e4f7f8a11").unwrap();
    let pane = &window_view(&me, &me, &reading)["windows"][0]["panes"][0];
    assert_eq!(pane["kind"], "app");
    assert_eq!(pane["app"], json!({"id": "notes", "view": "aside"}));
    assert!(pane.get("title").is_none());
}

#[test]
fn read_window_says_each_pane_in_words_and_where_the_caller_is() {
    use nessa_workspace_windows::PublishedWindow;
    use nessa_workspace_windows::{
        WidgetRef, WindowArrangement, WindowColumn, WindowPane, WorkspaceWindow,
    };
    let me = ConversationId::new("0b3b8f0e-6f43-4a51-9d55-0e7e4f7f8a11").unwrap();
    let other = ConversationId::new("1c4c9f1f-7054-4b62-8e66-1f8f5f8f9b22").unwrap();
    let hidden = ConversationId::new("2d5daf2f-8165-4c73-9f77-2f9f6f9fac33").unwrap();
    let window = WorkspaceWindow::new(
        WindowArrangement::Columns,
        false,
        true,
        WindowShowing::Panes,
        WindowPanel::new(false, vec![], None).unwrap(),
        vec![
            WindowColumn::new(
                40,
                vec![
                    WindowPane::new(100, false, PaneContent::Conversation(other.clone())).unwrap(),
                ],
            )
            .unwrap(),
            WindowColumn::new(
                60,
                vec![
                    WindowPane::new(50, true, PaneContent::Conversation(me.clone())).unwrap(),
                    WindowPane::new(25, false, PaneContent::Conversation(hidden.clone())).unwrap(),
                    WindowPane::new(
                        25,
                        false,
                        PaneContent::Widget(
                            WidgetRef::new("files".into(), "readme".into()).unwrap(),
                        ),
                    )
                    .unwrap(),
                ],
            )
            .unwrap(),
        ],
    )
    .unwrap();
    let reading = WindowReading {
        windows: vec![PublishedWindow {
            id: "7d9f2a4e-1b3c-4d5e-8f60-718293a4b5c6".into(),
            revision: 3,
            window: Arc::new(window),
        }],
        conversations: std::collections::HashMap::from([
            (
                me.clone(),
                PaneConversation::Shown {
                    title: Some("hi".into()),
                    agent: Some(AgentId::CLAUDE),
                    model: "claude-opus-5".into(),
                },
            ),
            (
                other.clone(),
                PaneConversation::Shown {
                    title: Some("Hey".into()),
                    agent: Some(AgentId::CODEX),
                    model: "gpt-6-astra".into(),
                },
            ),
            (hidden.clone(), PaneConversation::Unavailable),
        ]),
    };
    let view = window_view(&me, &me, &reading);
    assert_eq!(
        view["you"],
        json!({"threadId": me.to_string(), "shown": true, "window": 1, "pane": 2,
                   "position": "top right", "focused": true, "covered": false})
    );
    let window = &view["windows"][0];
    assert_eq!(window["sidebar"], "closed");
    assert_eq!(window["sessionList"], "open");
    assert_eq!(window["showing"], "panes");
    assert_eq!(window["panel"]["open"], "closed");
    assert_eq!(window["panel"]["tabs"], json!([]));
    assert!(window["panel"].get("front").is_none());
    let panes = window["panes"].as_array().unwrap();
    assert_eq!(panes[0]["position"], "left");
    assert_eq!(panes[0]["title"], "Hey");
    assert_eq!(panes[0]["agent"], "codex");
    assert_eq!(panes[0]["you"], false);
    assert_eq!(panes[0]["widthPercent"], 40);
    assert_eq!(panes[1]["you"], true);
    assert_eq!(panes[2]["position"], "middle right");
    assert_eq!(panes[2]["available"], false);
    assert!(panes[2].get("title").is_none());
    assert_eq!(panes[3]["kind"], "widget");
    assert_eq!(
        panes[3]["widget"],
        json!({"plugin": "files", "id": "readme"})
    );

    let another = ConversationId::new("3e6ebf3f-9276-4d84-8f88-3fafafafbd44").unwrap();
    let elsewhere = window_view(&another, &another, &reading);
    assert_eq!(elsewhere["you"]["shown"], false);
    let beside_me = window_view(&another, &me, &reading);
    assert_eq!(
        beside_me["you"],
        json!({"threadId": another.to_string(), "shown": true, "window": 1, "pane": 2,
                   "position": "top right", "focused": true, "covered": false})
    );
}

#[test]
fn read_window_says_the_focused_chats_panel() {
    use nessa_workspace_windows::PublishedWindow;
    use nessa_workspace_windows::{
        WidgetRef, WindowArrangement, WindowColumn, WindowPane, WorkspaceWindow,
    };
    let me = ConversationId::new("0b3b8f0e-6f43-4a51-9d55-0e7e4f7f8a11").unwrap();
    let other = ConversationId::new("1c4c9f1f-7054-4b62-8e66-1f8f5f8f9b22").unwrap();
    let tab = |plugin: &str, id: &str| WidgetRef::new(plugin.into(), id.into()).unwrap();
    let subagents = tab("subagents", "chat");
    let app = tab("mcp:huddle", "call-1");
    let notes = tab("subagents", "other");
    let reading_of =
        |focused: ConversationId, open: bool, tabs: Vec<WidgetRef>, front: Option<WidgetRef>| {
            let window = WorkspaceWindow::new(
                WindowArrangement::Columns,
                true,
                false,
                WindowShowing::Panes,
                WindowPanel::new(open, tabs, front).unwrap(),
                vec![WindowColumn::new(
                    100,
                    vec![WindowPane::new(100, true, PaneContent::Conversation(focused)).unwrap()],
                )
                .unwrap()],
            )
            .unwrap();
            window_view(
                &me,
                &me,
                &WindowReading {
                    windows: vec![PublishedWindow {
                        id: "7d9f2a4e-1b3c-4d5e-8f60-718293a4b5c6".into(),
                        revision: 1,
                        window: Arc::new(window),
                    }],
                    conversations: Default::default(),
                },
            )
        };
    let said = |view: Value| view["windows"][0]["panel"].clone();
    let closed = said(reading_of(
        me.clone(),
        false,
        vec![subagents.clone(), app.clone()],
        Some(subagents.clone()),
    ));
    assert_eq!(closed["open"], "closed");
    assert_eq!(
        closed["tabs"],
        json!([
            {"plugin": "subagents", "id": "chat"},
            {"plugin": "mcp:huddle", "id": "call-1"}
        ])
    );
    assert_eq!(
        closed["front"],
        json!({"plugin": "subagents", "id": "chat"})
    );
    let open = said(reading_of(
        me.clone(),
        true,
        vec![subagents.clone(), app.clone()],
        Some(subagents.clone()),
    ));
    assert_eq!(open["open"], "open");
    assert_eq!(open["tabs"], closed["tabs"]);
    assert_eq!(open["front"], closed["front"]);
    let front = said(reading_of(
        me.clone(),
        true,
        vec![subagents.clone(), app.clone()],
        Some(app),
    ));
    assert_eq!(front["open"], "open");
    assert_eq!(front["tabs"], open["tabs"]);
    assert_eq!(
        front["front"],
        json!({"plugin": "mcp:huddle", "id": "call-1"})
    );
    let switched = said(reading_of(other, true, vec![notes.clone()], Some(notes)));
    assert_eq!(switched["open"], "open");
    assert_eq!(
        switched["tabs"],
        json!([{"plugin": "subagents", "id": "other"}])
    );
    assert_eq!(switched["front"]["id"], "other");
    let empty = said(reading_of(me.clone(), true, vec![], None));
    assert_eq!(empty["open"], "open");
    assert_eq!(empty["tabs"], json!([]));
    assert!(empty.get("front").is_none());
}

#[test]
fn read_window_names_the_focused_pane_says_what_is_covered_and_fits_one_result() {
    use nessa_workspace_windows::PublishedWindow;
    use nessa_workspace_windows::{WindowArrangement, WindowColumn, WindowPane, WorkspaceWindow};
    let me = ConversationId::new("0b3b8f0e-6f43-4a51-9d55-0e7e4f7f8a11").unwrap();
    let shown = |showing, focused| {
        Arc::new(
            WorkspaceWindow::new(
                WindowArrangement::Columns,
                true,
                true,
                showing,
                WindowPanel::new(false, vec![], None).unwrap(),
                vec![WindowColumn::new(
                    100,
                    vec![
                        WindowPane::new(100, focused, PaneContent::Conversation(me.clone()))
                            .unwrap(),
                    ],
                )
                .unwrap()],
            )
            .unwrap(),
        )
    };
    let published = |window| PublishedWindow {
        id: "7d9f2a4e-1b3c-4d5e-8f60-718293a4b5c6".into(),
        revision: 1,
        window,
    };
    let reading = WindowReading {
        windows: vec![
            published(shown(WindowShowing::Panes, false)),
            published(shown(WindowShowing::Agents, true)),
        ],
        conversations: Default::default(),
    };
    let view = window_view(&me, &me, &reading);
    assert_eq!(view["you"]["window"], 2);
    assert_eq!(view["you"]["covered"], true);
    assert_eq!(view["windows"][1]["covered"], true);
    assert!(view.get("more").is_none());

    let other = ConversationId::new("1c4c9f1f-7054-4b62-8e66-1f8f5f8f9b22").unwrap();
    let full = |content: &dyn Fn() -> PaneContent| {
        published(Arc::new(
            WorkspaceWindow::new(
                WindowArrangement::Columns,
                true,
                true,
                WindowShowing::Panes,
                WindowPanel::new(false, vec![], None).unwrap(),
                (0..8)
                    .map(|_| {
                        WindowColumn::new(
                            12,
                            (0..8)
                                .map(|_| WindowPane::new(12, false, content()).unwrap())
                                .collect(),
                        )
                        .unwrap()
                    })
                    .collect(),
            )
            .unwrap(),
        ))
    };
    let mut windows: Vec<_> = (0..6)
        .map(|_| full(&|| PaneContent::Conversation(other.clone())))
        .collect();
    windows.push(full(&|| PaneContent::Conversation(me.clone())));
    let view = window_view(
        &me,
        &me,
        &WindowReading {
            windows,
            conversations: Default::default(),
        },
    );
    let listed = view["windows"].as_array().unwrap();
    assert!(view["more"].as_u64().unwrap() > 0);
    assert_eq!(listed.len() + view["more"].as_u64().unwrap() as usize, 7);
    assert_eq!(view["you"]["window"], 7);
    assert!(listed.iter().any(|window| window["window"] == 7));
    assert_eq!(answer(view)["isError"], false);
}

#[tokio::test]
async fn calls_before_service_attachment_fail_honestly() {
    let server = ConversationTools::new(std::sync::Arc::new(
        nessa_types::agents::AgentRegistry::compiled(),
    ));
    let (_, stop) = watch::channel(false);
    let value = server
        .call(
            &SessionId::new("source").unwrap(),
            "call".into(),
            "create_thread".into(),
            json!({}),
            stop,
        )
        .await
        .result;
    assert_eq!(value["isError"], true);
    assert_eq!(
        value["structuredContent"]["error"],
        "agent_tools_unavailable"
    );
}
