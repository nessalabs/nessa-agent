//! Internal identity guards complement public session-boundary tests.
use super::ToolCall;
use crate::agent_execution::{
    executions::ExecutionId,
    tools::{
        FileLocation, FilePath, McpCallArguments, McpTool, ToolCallId, ToolCallInput,
        ToolCallUpdate, ToolContent,
    },
    ExecutionError,
};

#[test]
fn rejected_internal_updates_preserve_tool_identity_and_observation() {
    let execution = ExecutionId::new("execution").unwrap();
    let id = ToolCallId::new("tool").unwrap();
    let update = |id| ToolCallUpdate::new(id, Some("retained".into()), None, None, None, None);
    let mut tool = ToolCall::new(execution.clone(), update(id.clone()));
    let before = tool.observation().clone();
    assert_eq!(
        tool.apply_reversible(&ExecutionId::new("other").unwrap(), update(id.clone()))
            .map(drop),
        Err(ExecutionError::DifferentExecution)
    );
    assert_eq!(
        tool.apply_reversible(&execution, update(ToolCallId::new("other").unwrap()))
            .map(drop),
        Err(ExecutionError::DifferentTool)
    );
    assert_eq!(tool.id(), &id);
    assert_eq!(tool.execution_id(), &execution);
    assert_eq!(tool.observation(), &before);
    let replacement = ToolCallUpdate::new(id, Some("replacement".into()), None, None, None, None);
    let predicted = tool.payload_bytes_after(&replacement);
    tool.apply_reversible(&execution, replacement).unwrap();
    assert_eq!(tool.observation().title().as_deref(), Some("replacement"));
    assert_eq!(tool.payload_bytes(), predicted);
    assert_eq!(
        ToolCall::initial_payload_bytes(&execution, &update(tool.id().clone())),
        execution.as_str().len() + tool.id().as_str().len() + "retained".len()
    );
}

#[test]
fn an_update_that_names_another_mcp_tool_leaves_the_observation_as_it_was() {
    let execution = ExecutionId::new("execution").unwrap();
    let update = |title: &str, tool| {
        ToolCallUpdate::new(
            ToolCallId::new("tool").unwrap(),
            Some(title.into()),
            None,
            None,
            None,
            None,
        )
        .with_mcp_tool(McpTool::new("charts", tool).unwrap())
    };
    let mut tool = ToolCall::new(execution.clone(), update("retained", "show"));
    let before = tool.observation().clone();
    assert_eq!(
        tool.apply_reversible(&execution, update("changed", "hide"))
            .map(drop),
        Err(ExecutionError::DifferentMcpTool)
    );
    assert_eq!(tool.observation(), &before);
    tool.apply_reversible(&execution, update("retained", "show"))
        .unwrap();
    assert_eq!(tool.observation(), &before);
}

#[test]
fn the_predicted_payload_is_the_size_after_the_update() {
    let execution = ExecutionId::new("execution").unwrap();
    let id = || ToolCallId::new("tool").unwrap();
    let nothing = || ToolCallUpdate::new(id(), None, None, None, None, None);
    let full = |text: &str| {
        ToolCallUpdate::new(
            id(),
            Some(text.into()),
            None,
            None,
            Some(vec![FileLocation::new(
                FilePath::new(format!("/{text}")).unwrap(),
                None,
            )]),
            Some(vec![ToolContent::text(text)]),
        )
        .with_mcp_tool(McpTool::new("charts", "show").unwrap())
        .with_mcp_arguments(McpCallArguments::new(format!("{{\"a\":\"{text}\"}}")).unwrap())
        .with_input(ToolCallInput::new(format!("{{\"b\":\"{text}\"}}")).unwrap())
    };
    let mut tool = ToolCall::new(execution.clone(), full("one"));
    for update in [nothing(), full("a longer one"), nothing()] {
        let predicted = tool.payload_bytes_after(&update);
        tool.apply_reversible(&execution, update).unwrap();
        assert_eq!(tool.payload_bytes(), predicted);
    }
}
