use super::*;

fn content_pointer(observation: &ToolObservation) -> *const ToolContent {
    observation.content().as_ref().unwrap().as_ptr()
}

#[test]
fn sparse_replacement_and_rollback_move_existing_large_payloads() {
    let id = ToolCallId::new("tool").unwrap();
    let original = ToolObservation::default().with_update(ToolCallUpdate::new(
        id.clone(),
        Some("t".repeat(1024 * 1024)),
        None,
        None,
        None,
        Some(vec![ToolContent::text("c".repeat(1024 * 1024))]),
    ));
    let title = original.title().as_ref().unwrap().as_ptr();
    let content = content_pointer(&original);
    let (replacement, undo) = original.with_reversible_update(ToolCallUpdate::new(
        id.clone(),
        Some("new title".into()),
        None,
        Some(ToolStatus::Running),
        None,
        None,
    ));
    assert_eq!(content_pointer(&replacement), content);
    assert_eq!(undo.previous.title().as_ref().unwrap().as_ptr(), title);
    assert!(undo.previous.content().is_none());
    let restored = replacement.restored(undo);
    assert_eq!(restored.title().as_ref().unwrap().as_ptr(), title);
    assert_eq!(content_pointer(&restored), content);
    assert_eq!(restored.status(), &None);
    let (cleared, undo) = restored.with_reversible_update(ToolCallUpdate::new(
        id,
        None,
        None,
        None,
        None,
        Some(Vec::new()),
    ));
    assert!(cleared.content().as_ref().unwrap().is_empty());
    assert_eq!(content_pointer(&undo.previous), content);
    let restored = cleared.restored(undo);
    assert_eq!(restored.title().as_ref().unwrap().as_ptr(), title);
    assert_eq!(content_pointer(&restored), content);
}

#[test]
fn an_observation_rebuilt_from_its_update_is_the_same_observation() {
    let id = ToolCallId::new("tool").unwrap();
    let full = ToolObservation::default().with_update(
        ToolCallUpdate::new(
            id.clone(),
            Some("title".into()),
            Some(ToolKind::Fetch),
            Some(ToolStatus::Failed),
            Some(vec![FileLocation::new(
                FilePath::new("a").unwrap(),
                Some(2),
            )]),
            Some(vec![
                ToolContent::text("text"),
                ToolContent::structured("{}").unwrap(),
            ]),
        )
        .with_mcp_tool(McpTool::new("server", "tool").unwrap()),
    );
    let update = full.as_update(id.clone());
    assert_eq!(update.id(), &id);
    assert_eq!(ToolObservation::default().with_update(update), full);
    let empty = ToolObservation::default();
    assert_eq!(empty.clone().with_update(empty.as_update(id)), empty);
}

#[test]
fn rollback_restores_the_mcp_identity_an_update_replaced_or_left() {
    let id = ToolCallId::new("tool").unwrap();
    let bare = || ToolCallUpdate::new(id.clone(), None, None, None, None, None);
    let first = McpTool::new("first", "tool").unwrap();
    let second = McpTool::new("second", "tool").unwrap();
    let original = ToolObservation::default().with_update(bare().with_mcp_tool(first.clone()));
    let (replaced, undo) = original.with_reversible_update(bare().with_mcp_tool(second.clone()));
    assert_eq!(replaced.mcp_tool(), Some(&second));
    assert_eq!(replaced.restored(undo).mcp_tool(), Some(&first));
    let original = ToolObservation::default().with_update(bare().with_mcp_tool(first.clone()));
    let (kept, undo) = original.with_reversible_update(bare());
    assert_eq!(kept.mcp_tool(), Some(&first));
    assert_eq!(kept.restored(undo).mcp_tool(), Some(&first));
    let (named, undo) =
        ToolObservation::default().with_reversible_update(bare().with_mcp_tool(first));
    assert!(named.mcp_tool().is_some());
    assert_eq!(named.restored(undo).mcp_tool(), None);
}

#[test]
fn a_tool_input_is_one_object_within_the_bound_and_rollback_restores_it() {
    let at_the_bound = format!(r#"{{"a":"{}"}}"#, "x".repeat(MAX_TOOL_INPUT_BYTES - 8));
    assert!(ToolCallInput::new(at_the_bound.clone()).is_ok());
    assert!(matches!(
        ToolCallInput::new(format!("{at_the_bound} ")),
        Err(ExecutionError::ValueTooLong {
            field: "tool input",
            ..
        })
    ));
    assert_eq!(
        ToolCallInput::new(String::from("[1]")).unwrap_err(),
        ExecutionError::InvalidToolInput
    );
    let id = ToolCallId::new("tool").unwrap();
    let bare = || ToolCallUpdate::new(id.clone(), None, None, None, None, None);
    let input = ToolCallInput::new(r#"{"cmd":"ls"}"#).unwrap();
    let original = ToolObservation::default().with_update(bare().with_input(input.clone()));
    assert_eq!(original.input(), Some(&input));
    assert!(original.payload_bytes() >= input.as_str().len());
    let longer = ToolCallInput::new(r#"{"cmd":"ls -la"}"#).unwrap();
    assert_eq!(
        original.payload_bytes_after(&bare()),
        original.payload_bytes()
    );
    assert_eq!(
        original.payload_bytes_after(&bare().with_input(longer)),
        original.payload_bytes() + 4
    );
    let arguments = McpCallArguments::new(String::from(r#"{"q":1}"#)).unwrap();
    assert_eq!(
        original.payload_bytes_after(&bare().with_mcp_arguments(arguments.clone())),
        original.payload_bytes() + size_of::<McpCallArguments>() + arguments.as_str().len()
    );
    let (kept, undo) = original.clone().with_reversible_update(bare());
    assert_eq!(kept.input(), Some(&input));
    assert_eq!(kept.restored(undo).input(), Some(&input));
    let (replaced, undo) =
        original.with_reversible_update(bare().with_input(ToolCallInput::new("{}").unwrap()));
    assert_eq!(replaced.input().map(ToolCallInput::as_str), Some("{}"));
    let rebuilt = ToolObservation::default().with_update(replaced.clone().as_update(id));
    assert_eq!(rebuilt, replaced);
    assert_eq!(replaced.restored(undo).input(), Some(&input));
}

#[test]
fn mcp_call_arguments_are_one_object_within_the_bound_and_an_update_keeps_them() {
    let at_the_bound = format!(r#"{{"a":"{}"}}"#, "x".repeat(MAX_MCP_ARGUMENTS_BYTES - 8));
    assert_eq!(at_the_bound.len(), MAX_MCP_ARGUMENTS_BYTES);
    let kept = McpCallArguments::new(at_the_bound.clone()).unwrap();
    assert_eq!(kept.as_str(), at_the_bound);
    assert!(matches!(
        McpCallArguments::new(format!("{at_the_bound} ")),
        Err(ExecutionError::ValueTooLong {
            field: "mcp tool arguments",
            max_bytes: MAX_MCP_ARGUMENTS_BYTES,
        })
    ));
    assert_eq!(
        McpCallArguments::new("[1]").unwrap_err(),
        ExecutionError::InvalidMcpCallArguments
    );
    assert_eq!(
        McpCallArguments::new("null").unwrap_err(),
        ExecutionError::InvalidMcpCallArguments
    );
    let id = ToolCallId::new("tool").unwrap();
    let bare = || ToolCallUpdate::new(id.clone(), None, None, None, None, None);
    let arguments = McpCallArguments::new(r#"{"city":"Oslo"}"#).unwrap();
    let original =
        ToolObservation::default().with_update(bare().with_mcp_arguments(arguments.clone()));
    assert_eq!(original.mcp_arguments(), Some(&arguments));
    let (kept, undo) = original.clone().with_reversible_update(bare());
    assert_eq!(kept.mcp_arguments(), Some(&arguments));
    assert_eq!(kept.restored(undo).mcp_arguments(), Some(&arguments));
    let (replaced, undo) = original
        .with_reversible_update(bare().with_mcp_arguments(McpCallArguments::new("{}").unwrap()));
    assert_eq!(
        replaced.mcp_arguments().map(McpCallArguments::as_str),
        Some("{}")
    );
    let rebuilt = ToolObservation::default().with_update(replaced.clone().as_update(id.clone()));
    assert_eq!(
        rebuilt.mcp_arguments().map(McpCallArguments::as_str),
        Some("{}")
    );
    assert_eq!(replaced.restored(undo).mcp_arguments(), Some(&arguments));

    let input = ToolCallInput::new(r#"{"k":1}"#).unwrap();
    let rich_update = bare()
        .with_mcp_arguments(arguments.clone())
        .with_input(input.clone())
        .with_tool_name("Read")
        .with_outcome_class(ToolOutcomeClass::Ok)
        .with_target_fingerprint("0123456789abcdef");
    assert_eq!(rich_update.mcp_arguments(), Some(&arguments));
    assert_eq!(rich_update.input(), Some(&input));
    assert_eq!(rich_update.tool_name(), Some("Read"));
    assert_eq!(rich_update.outcome_class(), Some(ToolOutcomeClass::Ok));
    assert_eq!(rich_update.target_fingerprint(), Some("0123456789abcdef"));

    let obs = ToolObservation::default().with_update(rich_update.clone());
    assert!(obs.payload_bytes_after(&rich_update) >= obs.payload_bytes());
    assert_eq!(obs.payload_bytes_after(&bare()), obs.payload_bytes());

    let (renamed, rename_undo) = obs
        .clone()
        .with_reversible_update(bare().with_tool_name("Write"));
    assert_eq!(renamed.tool_name(), Some("Write"));
    assert_eq!(renamed.restored(rename_undo), obs);
}

#[test]
fn tool_name_outcome_and_target_fingerprint_validate_and_restore_on_rollback() {
    use crate::agent_execution::tools::{
        is_valid_target_fingerprint, is_valid_tool_name, validate_target_fingerprint,
        validate_tool_name, MAX_TOOL_NAME_BYTES,
    };

    assert_eq!(
        validate_tool_name(""),
        Err(ExecutionError::EmptyValue("tool name"))
    );
    assert_eq!(
        validate_tool_name("bad name"),
        Err(ExecutionError::InvalidToolName)
    );
    assert!(matches!(
        validate_tool_name(&"a".repeat(MAX_TOOL_NAME_BYTES + 1)),
        Err(ExecutionError::ValueTooLong {
            field: "tool name",
            max_bytes: MAX_TOOL_NAME_BYTES,
        })
    ));
    assert!(!is_valid_tool_name(""));
    assert!(!is_valid_tool_name(&"a".repeat(MAX_TOOL_NAME_BYTES + 1)));
    assert!(!is_valid_tool_name("bad name"));
    assert!(is_valid_tool_name("exec_command"));
    assert!(validate_tool_name("exec_command").is_ok());
    assert!(validate_tool_name("nessa/read_transcript").is_ok());

    assert_eq!(
        validate_target_fingerprint("0123456789abcde"),
        Err(ExecutionError::InvalidTargetFingerprint)
    );
    assert_eq!(
        validate_target_fingerprint("0123456789ABCDEF"),
        Err(ExecutionError::InvalidTargetFingerprint)
    );
    assert!(is_valid_target_fingerprint("0123456789abcdef"));
    assert!(validate_target_fingerprint("0123456789abcdef").is_ok());

    let id = ToolCallId::new("tool").unwrap();
    let bare = || ToolCallUpdate::new(id.clone(), None, None, None, None, None);
    let started = ToolObservation::default().with_update(
        bare()
            .with_tool_name("exec_command")
            .with_target_fingerprint("0123456789abcdef"),
    );
    assert_eq!(started.tool_name(), Some("exec_command"));
    assert_eq!(started.target_fingerprint(), Some("0123456789abcdef"));
    assert_eq!(started.outcome_class(), None);

    let (finished, undo) = started.clone().with_reversible_update(
        bare()
            .with_outcome_class(ToolOutcomeClass::NonZeroExit { code: 2 })
            .with_target_fingerprint("fedcba9876543210"),
    );
    assert_eq!(finished.tool_name(), Some("exec_command"));
    assert_eq!(
        finished.outcome_class(),
        Some(ToolOutcomeClass::NonZeroExit { code: 2 })
    );
    assert_eq!(finished.target_fingerprint(), Some("fedcba9876543210"));
    assert_eq!(
        ToolObservation::default().with_update(finished.as_update(id)),
        finished
    );
    let restored = finished.restored(undo);
    assert_eq!(restored, started);
}

#[test]
fn fingerprint_helpers_cover_commands_paths_urls_keys_wrappers_flags_and_observations() {
    use crate::agent_execution::tools::{
        attach_derived_fingerprint, fingerprint_command_target, fingerprint_keys_target,
        fingerprint_path_target, fingerprint_url_target, is_valid_target_fingerprint, FileLocation,
        FilePath, McpTool,
    };

    let bare = || {
        ToolCallUpdate::new(
            ToolCallId::new("call-1").unwrap(),
            None,
            None,
            None,
            None,
            None,
        )
    };
    let fp_a = fingerprint_command_target(
        "/bin/bash -lc 'API_TOKEN=sk-secret-aaa curl --header \"Authorization: Bearer sk-secret-aaa\" https://api.example.com/v1'",
    )
    .unwrap();
    let fp_b = fingerprint_command_target(
        "API_TOKEN=sk-secret-bbb curl --header \"Authorization: Bearer sk-secret-bbb\" https://api.example.com/v2",
    )
    .unwrap();
    assert!(is_valid_target_fingerprint(&fp_a));
    assert_eq!(fp_a, fp_b);
    assert!(!fp_a.contains("secret"));
    assert_ne!(
        fingerprint_command_target("cargo clippy --workspace").unwrap(),
        fingerprint_command_target("cargo test --workspace").unwrap()
    );

    assert_eq!(
        fingerprint_path_target("./crates//nessa-acp/src/lib.rs"),
        fingerprint_path_target("crates/nessa-acp/src/lib.rs")
    );
    let mcp = bare().with_mcp_tool(McpTool::new("nessa", "query").unwrap());
    let mcp_a =
        attach_derived_fingerprint(mcp.clone(), None, None, None, vec!["b".into(), "a".into()]);
    let mcp_b = attach_derived_fingerprint(mcp, None, None, None, vec!["a".into(), "b".into()]);
    assert_eq!(mcp_a.target_fingerprint(), mcp_b.target_fingerprint());

    assert!(fingerprint_path_target("   ").is_none());
    assert!(fingerprint_path_target("file://./.").is_none());
    assert!(fingerprint_path_target("/").is_some());
    assert!(fingerprint_path_target("/etc/hosts").is_some());

    assert!(fingerprint_command_target("").is_none());
    assert!(fingerprint_command_target("=bad arg").is_none());
    assert!(fingerprint_command_target("$$invalid$$").is_none());
    assert!(fingerprint_command_target("sh -c \"git --version\"").is_some());
    assert!(fingerprint_command_target("sh -c").is_none());
    assert!(fingerprint_command_target("sh -cfoo echo").is_some());
    assert!(fingerprint_command_target("bash -c ls -la").is_some());
    assert!(fingerprint_command_target("zsh -x echo hi").is_some());
    assert!(fingerprint_command_target("git --123").is_some());
    assert!(fingerprint_command_target("git -abcdefg").is_some());
    assert!(fingerprint_command_target("git -").is_some());
    assert!(fingerprint_command_target("git --").is_some());
    assert!(fingerprint_command_target("git key=val").is_some());
    assert!(fingerprint_command_target("git MixedCaseToken").is_some());
    assert!(fingerprint_command_target("env FOO=1 command ls").is_some());

    assert!(fingerprint_url_target("not-a-url").is_none());
    assert!(fingerprint_url_target("https:///no-host").is_none());
    assert!(fingerprint_url_target("https://[::1/broken").is_none());
    assert_eq!(
        fingerprint_url_target("https://user:secret@Example.COM:8443/v1?k=v"),
        fingerprint_url_target("https://example.com/other")
    );
    assert!(fingerprint_url_target("http://[2001:db8::1]:8080/test").is_some());

    assert!(fingerprint_keys_target(Vec::new()).is_none());
    assert_eq!(
        fingerprint_keys_target(vec!["z".into(), "a".into(), "a".into()]),
        fingerprint_keys_target(vec!["a".into(), "z".into()])
    );

    let preset = bare().with_target_fingerprint("0123456789abcdef");
    assert_eq!(
        attach_derived_fingerprint(preset, Some("a.rs"), None, None, vec![]).target_fingerprint(),
        Some("0123456789abcdef")
    );

    let with_loc = ToolCallUpdate::new(
        ToolCallId::new("c-loc").unwrap(),
        None,
        Some(ToolKind::Read),
        None,
        Some(vec![FileLocation::new(
            FilePath::new("src/main.rs").unwrap(),
            None,
        )]),
        None,
    );
    assert!(
        attach_derived_fingerprint(with_loc, None, None, None, vec![])
            .target_fingerprint()
            .is_some()
    );

    let with_diff = ToolCallUpdate::new(
        ToolCallId::new("c-diff").unwrap(),
        None,
        Some(ToolKind::Edit),
        None,
        Some(vec![]),
        Some(vec![
            ToolContent::text("note"),
            ToolContent::diff(FilePath::new("src/lib.rs").unwrap(), None, "x"),
        ]),
    );
    assert!(
        attach_derived_fingerprint(with_diff, None, None, None, vec![])
            .target_fingerprint()
            .is_some()
    );

    let with_cmd = attach_derived_fingerprint(bare(), None, Some("cargo test"), None, vec![]);
    assert!(with_cmd.target_fingerprint().is_some());

    let fetch = ToolCallUpdate::new(
        ToolCallId::new("c-fetch").unwrap(),
        None,
        Some(ToolKind::Fetch),
        None,
        None,
        None,
    );
    assert!(attach_derived_fingerprint(
        fetch.clone(),
        None,
        None,
        Some("https://nessa.ai"),
        vec![]
    )
    .target_fingerprint()
    .is_some());
    assert!(
        attach_derived_fingerprint(fetch.clone(), None, None, Some("bad"), vec!["url".into()])
            .target_fingerprint()
            .is_some()
    );
    assert!(attach_derived_fingerprint(fetch, None, None, None, vec![])
        .target_fingerprint()
        .is_none());

    assert!(
        attach_derived_fingerprint(bare(), None, None, None, vec!["query".into()])
            .target_fingerprint()
            .is_some()
    );
}

#[test]
fn trace_facts_and_usage_accumulators_cover_all_variants_and_branches() {
    use crate::agent_execution::{
        executions::{
            ExecutionId, FinishReason, ModelChannel, PermissionFact, PromptUsage, ReportedUsage,
            ToolFact, ToolProgress, TurnIdentity, TurnObservations, TurnUsage, UsageCost,
        },
        permissions::{CustomPermissionCancellationReason, PermissionCancellationReasonView},
    };

    let id = TurnIdentity::new(
        "conv-1",
        "exec-1",
        "anthropic",
        "claude",
        "opus",
        Some(true),
    );
    assert_eq!(id.conversation_id, "conv-1");
    assert_eq!(id.native_hooks, Some(true));
    let _channels = [ModelChannel::Text, ModelChannel::Thought];
    let fact = ToolFact::new(
        "t-1",
        "Read",
        "function",
        ToolProgress::Completed,
        Some("{}".into()),
        Some("ok".into()),
    )
    .with_category_name(true);
    assert!(fact.category_name);
    let _other_progress = [ToolProgress::Running, ToolProgress::Failed];
    let _perms = [
        PermissionFact::Requested {
            id: "p1".into(),
            tool_id: "t1".into(),
            tool_name: "bash".into(),
            arguments: None,
            tool_type: "function".into(),
            category_name: false,
        },
        PermissionFact::Answered {
            id: "p1".into(),
            tool_id: "t1".into(),
            effect: "allow".into(),
            decider: "person".into(),
        },
        PermissionFact::Cancelled {
            id: "p2".into(),
            tool_id: "t2".into(),
            decider: "stop".into(),
        },
        PermissionFact::Declined {
            id: "p3".into(),
            tool_name: Some("write".into()),
        },
        PermissionFact::Deadline {
            id: "p4".into(),
            effect: "deny".into(),
        },
    ];
    for (reason, text, err) in [
        (FinishReason::Stop, "stop", None),
        (FinishReason::ToolCalls, "tool_calls", None),
        (FinishReason::Length, "length", Some("output_limit")),
        (
            FinishReason::RequestLimit,
            "max_turn_requests",
            Some("request_limit"),
        ),
        (FinishReason::Refused, "refusal", Some("refused")),
        (FinishReason::Cancelled, "cancelled", Some("cancelled")),
        (FinishReason::Failed, "error", Some("turn_failed")),
    ] {
        assert_eq!(reason.as_str(), text);
        assert_eq!(reason.error_type(), err);
    }

    assert!(UsageCost::new("", "USD").is_none());
    assert!(UsageCost::new("0.01", "").is_none());
    assert!(UsageCost::new("x".repeat(UsageCost::MAX_FIELD_BYTES + 1), "USD").is_none());
    assert!(UsageCost::new("0.01 usd", "USD").is_none());
    let cost = UsageCost::new("0.025", "USD").unwrap();
    assert_eq!(cost.amount(), "0.025");
    assert_eq!(cost.currency(), "USD");

    assert!(PromptUsage::new(1, 100, None, None, None, None).is_none());
    assert!(PromptUsage::new(1, 100, Some(10), None, None, None).is_some());
    assert!(PromptUsage::new(1, 100, None, Some(10), None, None).is_some());
    assert!(PromptUsage::new(1, 100, None, None, Some(10), None).is_some());
    assert!(PromptUsage::new(1, 100, None, None, None, Some(10)).is_some());
    assert!(PromptUsage::from_parts(1, 100, None, None, None, None, Some(1), None, None).is_some());
    assert!(PromptUsage::from_parts(1, 100, None, None, None, None, None, Some(1), None).is_some());
    let full = PromptUsage::from_parts(
        9,
        500,
        Some(1),
        Some(2),
        Some(3),
        Some(4),
        Some(50),
        Some(200),
        Some(cost.clone()),
    )
    .unwrap();
    assert_eq!(
        (
            full.prompt_id(),
            full.at_ms(),
            full.input(),
            full.output(),
            full.reasoning(),
            full.cache_read(),
            full.context_used(),
            full.context_size(),
            full.cost()
        ),
        (
            9,
            500,
            Some(1),
            Some(2),
            Some(3),
            Some(4),
            Some(50),
            Some(200),
            Some(&cost)
        )
    );

    let empty = ReportedUsage::new();
    let all = ReportedUsage::new()
        .with_input_tokens(11)
        .with_output_tokens(22)
        .with_reasoning_tokens(33)
        .with_cache_read_tokens(44)
        .with_context_used(55)
        .with_context_size(66)
        .with_cost("1.23", "USD");
    assert_eq!(empty.clone().merged(all.clone()), all);
    assert_eq!(all.clone().merged(empty), all);

    let mut tu = TurnUsage::new();
    tu.observe(&ReportedUsage::new().with_cost("bad cost", "USD"));
    tu.observe(&ReportedUsage::new().with_cost("0.10", ""));
    tu.observe(
        &ReportedUsage::new()
            .with_input_tokens(10)
            .with_output_tokens(20)
            .with_reasoning_tokens(5)
            .with_cache_read_tokens(3)
            .with_context_used(100)
            .with_context_size(1_000)
            .with_cost("0.10", "USD"),
    );
    tu.observe(
        &ReportedUsage::new()
            .with_input_tokens(2)
            .with_output_tokens(4)
            .with_reasoning_tokens(1)
            .with_cache_read_tokens(7),
    );
    assert_eq!(tu.clone().settle(1, 200, None).unwrap().input(), Some(12));
    assert_eq!(
        tu.clone()
            .settle(2, 250, Some(&ReportedUsage::new()))
            .unwrap()
            .cost()
            .unwrap()
            .amount(),
        "0.10"
    );
    assert_eq!(
        tu.clone()
            .settle(2, 300, Some(&ReportedUsage::new().with_cost("0.50", "")))
            .unwrap()
            .cost()
            .unwrap()
            .amount(),
        "0.10"
    );
    assert_eq!(
        tu.settle(3, 400, Some(&all))
            .unwrap()
            .cost()
            .unwrap()
            .amount(),
        "1.23"
    );

    let mut obs = TurnObservations::default();
    obs.observe_usage(false, &ReportedUsage::new().with_input_tokens(5));
    obs.release_before_turn(true);
    assert_eq!(
        obs.take_usage().settle(1, 1, None).unwrap().input(),
        Some(5)
    );
    obs.observe_usage(false, &ReportedUsage::new().with_input_tokens(9));
    assert!(obs.take_usage().settle(1, 1, None).is_none());
    obs.accept_before_turn();
    obs.observe_usage(false, &ReportedUsage::new().with_input_tokens(7));
    obs.release_before_turn(false);
    assert!(obs.take_usage().settle(1, 1, None).is_none());
    obs.observe_usage(true, &ReportedUsage::new().with_input_tokens(8));
    obs.abort_dispatch();
    assert!(obs.take_usage().settle(1, 1, None).is_none());

    let exec = ExecutionId::new("exec-1").unwrap();
    let other_exec = ExecutionId::new("exec-2").unwrap();
    let mk_tool = |name: &str, status: Option<ToolStatus>| {
        ToolCallUpdate::new(
            ToolCallId::new(name).unwrap(),
            None,
            None,
            status,
            None,
            None,
        )
    };
    obs.note_decision(
        ToolCallId::new("t-cap").unwrap(),
        ToolOutcomeClass::DeniedByPerson,
        1,
    );
    obs.note_decision(
        ToolCallId::new("t-over-cap").unwrap(),
        ToolOutcomeClass::DeniedByPolicy,
        1,
    );
    obs.begin_turn();
    obs.note_client_cancellation(
        ToolCallId::new("c-policy").unwrap(),
        Some(PermissionCancellationReasonView::PolicyRefusal),
        8,
    );
    let custom_reason = CustomPermissionCancellationReason::new("guard", "no").unwrap();
    obs.note_client_cancellation(
        ToolCallId::new("c-person").unwrap(),
        Some(PermissionCancellationReasonView::Custom(&custom_reason)),
        8,
    );
    obs.note_client_cancellation(ToolCallId::new("c-stop").unwrap(), None, 8);
    assert_eq!(
        obs.classify_terminal_tool(
            &exec,
            None,
            false,
            mk_tool("c-policy", Some(ToolStatus::Failed))
        )
        .outcome_class(),
        Some(ToolOutcomeClass::DeniedByPolicy)
    );
    assert_eq!(
        obs.classify_terminal_tool(
            &exec,
            None,
            false,
            mk_tool("c-person", Some(ToolStatus::Failed))
        )
        .outcome_class(),
        Some(ToolOutcomeClass::DeniedByPerson)
    );
    assert_eq!(
        obs.classify_terminal_tool(
            &exec,
            None,
            false,
            mk_tool("c-stop", Some(ToolStatus::Failed))
        )
        .outcome_class(),
        Some(ToolOutcomeClass::CancelledByStop)
    );
    assert_eq!(
        obs.classify_terminal_tool(
            &exec,
            None,
            false,
            mk_tool("c-preset-fail", Some(ToolStatus::Failed))
                .with_outcome_class(ToolOutcomeClass::TimedOut),
        )
        .outcome_class(),
        Some(ToolOutcomeClass::TimedOut)
    );
    assert_eq!(
        obs.classify_terminal_tool(
            &exec,
            Some(&exec),
            false,
            mk_tool("c-cancel-match", Some(ToolStatus::Failed)),
        )
        .outcome_class(),
        Some(ToolOutcomeClass::CancelledByStop)
    );
    assert_eq!(
        obs.classify_terminal_tool(
            &exec,
            Some(&other_exec),
            true,
            mk_tool("c-stopping", Some(ToolStatus::Failed)),
        )
        .outcome_class(),
        Some(ToolOutcomeClass::CancelledByStop)
    );
    assert_eq!(
        obs.classify_terminal_tool(
            &exec,
            Some(&other_exec),
            false,
            mk_tool("c-provider-err", Some(ToolStatus::Failed)),
        )
        .outcome_class(),
        Some(ToolOutcomeClass::ProviderToolError)
    );
    assert_eq!(
        obs.classify_terminal_tool(
            &exec,
            None,
            false,
            mk_tool("c-ok", Some(ToolStatus::Completed))
        )
        .outcome_class(),
        Some(ToolOutcomeClass::Ok)
    );
    assert_eq!(
        obs.classify_terminal_tool(
            &exec,
            None,
            false,
            mk_tool("c-preset-done", Some(ToolStatus::Completed))
                .with_outcome_class(ToolOutcomeClass::NonZeroExit { code: 1 }),
        )
        .outcome_class(),
        Some(ToolOutcomeClass::NonZeroExit { code: 1 })
    );
    assert_eq!(
        obs.classify_terminal_tool(
            &exec,
            None,
            false,
            mk_tool("c-running", Some(ToolStatus::Running))
        )
        .outcome_class(),
        None
    );
}
