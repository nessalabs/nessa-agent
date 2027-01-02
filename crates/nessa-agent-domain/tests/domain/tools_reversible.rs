use super::*;
use crate::agent_execution::tools::validate_tool_name;
use crate::agent_execution::tools::MAX_TOOL_NAME_BYTES;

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
    let rebuilt = ToolObservation::default().with_update(replaced.clone().as_update(id));
    assert_eq!(
        rebuilt.mcp_arguments().map(McpCallArguments::as_str),
        Some("{}")
    );
    assert_eq!(replaced.restored(undo).mcp_arguments(), Some(&arguments));
}

#[test]
fn tool_observation_reversible_updates_restore_tool_name_and_outcome_class() {
    let id = ToolCallId::new("call-1").unwrap();
    let initial = ToolObservation::default().with_update(
        ToolCallUpdate::new(
            id.clone(),
            None,
            None,
            Some(ToolStatus::Running),
            None,
            None,
        )
        .with_tool_name("exec_command"),
    );
    let (updated, undo) = initial.clone().with_reversible_update(
        ToolCallUpdate::new(id.clone(), None, None, Some(ToolStatus::Failed), None, None)
            .with_tool_name("bash")
            .with_outcome_class(ToolOutcomeClass::NonZeroExit { code: 2 }),
    );
    assert_eq!(updated.tool_name(), Some("bash"));
    assert_eq!(
        updated.outcome_class(),
        Some(ToolOutcomeClass::NonZeroExit { code: 2 })
    );
    assert_eq!(updated.as_update(id.clone()).tool_name(), Some("bash"));
    assert_eq!(updated.restored(undo), initial);
    assert_eq!(validate_tool_name("mcp__fs__read_file"), Ok(()));
    assert_eq!(
        validate_tool_name("bad name"),
        Err(ExecutionError::InvalidToolName)
    );
    assert!(matches!(
        validate_tool_name(&"a".repeat(MAX_TOOL_NAME_BYTES + 1)),
        Err(ExecutionError::ValueTooLong { .. })
    ));
}
