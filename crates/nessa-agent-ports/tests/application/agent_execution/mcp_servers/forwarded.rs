//! The store of forwarded results and arguments, and attaching each to the
//! call it belongs to: rows S9, S10, A7, A8, A15 and W1–W8, A10–A13 of the tables
//! in `docs/design/mcp-connections.md`, each test named after its row.
use super::*;
use nessa_agent_domain::agent_execution::tools::{McpCallArguments, McpTool, ToolCallId};

/// A call's update with `status` and `content`, naming an MCP tool when `mcp`.
fn call_update(
    status: Option<ToolStatus>,
    content: Option<Vec<ToolContent>>,
    mcp: bool,
) -> ToolCallUpdate {
    let update = ToolCallUpdate::new(id("toolu_1"), None, None, status, None, content);
    if mcp {
        update.with_mcp_tool(McpTool::new("mcptest", "report_rows").unwrap())
    } else {
        update
    }
}

/// Forwarded results holding one for `toolu_1`.
fn forwarded_rows() -> ForwardedResults {
    let forwarded = ForwardedResults::new();
    forwarded.record(id("toolu_1"), "mcptest", rows());
    forwarded
}

fn id(id: &str) -> ToolCallId {
    ToolCallId::new(id).unwrap()
}

fn rows() -> ToolContent {
    ToolContent::structured(r#"{"rows":[1,2]}"#).unwrap()
}

fn completed(content: Vec<ToolContent>) -> ToolCallUpdate {
    call_update(Some(ToolStatus::Completed), Some(content), true)
}

#[test]
fn w1_a_completed_update_with_content_gets_its_forwarded_result_after_its_content() {
    let forwarded = forwarded_rows();
    let said = ToolContent::text(r#"{"rows":[1,2]}"#);
    let update = attach_forwarded(completed(vec![said.clone()]), Some(&forwarded));
    assert_eq!(update.content(), &Some(vec![said, rows()]));
}

#[test]
fn w2_an_update_without_content_or_before_the_end_leaves_the_result_waiting() {
    let forwarded = forwarded_rows();
    // Claude's PostToolUse frame: completed-looking or not, it has no content.
    for status in [None, Some(ToolStatus::Completed)] {
        let update = attach_forwarded(call_update(status, None, true), Some(&forwarded));
        assert_eq!(update.content(), &None);
    }
    for status in [None, Some(ToolStatus::Pending), Some(ToolStatus::Running)] {
        let update = attach_forwarded(call_update(status, Some(vec![]), true), Some(&forwarded));
        assert_eq!(update.content(), &Some(vec![]));
    }
    // Still there for the completed update.
    let update = attach_forwarded(completed(vec![]), Some(&forwarded));
    assert_eq!(update.content(), &Some(vec![rows()]));
}

#[test]
fn w3_a_call_with_nothing_forwarded_keeps_its_text_alone() {
    let said = vec![ToolContent::text("Two rows")];
    let update = attach_forwarded(completed(said.clone()), Some(&ForwardedResults::new()));
    assert_eq!(update.content(), &Some(said));
}

#[test]
fn w4_a_second_completed_update_gets_nothing_more() {
    let forwarded = forwarded_rows();
    attach_forwarded(completed(vec![]), Some(&forwarded));
    let again = attach_forwarded(completed(vec![]), Some(&forwarded));
    assert_eq!(again.content(), &Some(vec![]));
}

#[test]
fn w5_a_call_naming_no_mcp_tool_takes_nothing() {
    let forwarded = forwarded_rows();
    let update = attach_forwarded(
        call_update(Some(ToolStatus::Completed), Some(vec![]), false),
        Some(&forwarded),
    );
    assert_eq!(update.content(), &Some(vec![]));
    assert_eq!(forwarded.take(&id("toolu_1"), "mcptest"), Some(rows()));
}

#[test]
fn w6_an_open_without_forwarded_results_leaves_the_update_as_it_was() {
    let update = attach_forwarded(completed(vec![]), None);
    assert_eq!(update.content(), &Some(vec![]));
}

#[test]
fn w7_a_failed_update_takes_nothing() {
    // The harness reports an `isError` result `failed`: its text is told,
    // and its structured content is not attached.
    let forwarded = forwarded_rows();
    let refused = vec![ToolContent::text("This tool always fails, on purpose.")];
    let update = attach_forwarded(
        call_update(Some(ToolStatus::Failed), Some(refused.clone()), true),
        Some(&forwarded),
    );
    assert_eq!(update.content(), &Some(refused));
    assert_eq!(forwarded.take(&id("toolu_1"), "mcptest"), Some(rows()));
}

#[test]
fn w8_a_call_to_another_server_takes_nothing() {
    // Kept for `toolu_1` as `mcptest`'s answer; a call of that id to another
    // server is not the call it answered.
    let forwarded = forwarded_rows();
    let other = ToolCallUpdate::new(
        id("toolu_1"),
        None,
        None,
        Some(ToolStatus::Completed),
        None,
        Some(vec![]),
    )
    .with_mcp_tool(McpTool::new("other", "report_rows").unwrap());
    let update = attach_forwarded(other, Some(&forwarded));
    assert_eq!(update.content(), &Some(vec![]));
    assert_eq!(forwarded.take(&id("toolu_1"), "mcptest"), Some(rows()));
}

fn structured(json: &str) -> ToolContent {
    ToolContent::structured(json).unwrap()
}

#[test]
fn s9_past_the_bound_the_oldest_result_is_dropped() {
    let forwarded = ForwardedResults::new();
    for call in 0..=MAX_FORWARDED_RESULTS {
        forwarded.record(
            id(&format!("toolu_{call}")),
            "mcptest",
            structured(&call.to_string()),
        );
    }
    assert_eq!(forwarded.results_len(), MAX_FORWARDED_RESULTS);
    assert_eq!(forwarded.take(&id("toolu_0"), "mcptest"), None);
    assert_eq!(
        forwarded.take(&id("toolu_1"), "mcptest"),
        Some(structured("1"))
    );
    let last = format!("toolu_{MAX_FORWARDED_RESULTS}");
    assert_eq!(
        forwarded.take(&id(&last), "mcptest"),
        Some(structured(&MAX_FORWARDED_RESULTS.to_string()))
    );
}

fn arguments(json: &str) -> McpCallArguments {
    McpCallArguments::new(json).unwrap()
}

#[test]
fn a15_an_execution_ending_drops_arguments_it_did_not_take_and_leaves_results() {
    let forwarded = ForwardedResults::new();
    forwarded.record(id("toolu_1"), "mcptest", rows());
    forwarded.record_arguments(id("toolu_1"), "mcptest", arguments(r#"{"city":"Oslo"}"#));
    forwarded.discard_arguments();
    assert_eq!(forwarded.arguments_len(), 0);
    assert_eq!(forwarded.results_len(), 1);
    assert_eq!(
        attach_arguments(
            call_update(Some(ToolStatus::Running), None, true),
            Some(&forwarded),
        )
        .mcp_arguments()
        .map(McpCallArguments::as_str),
        None
    );
    forwarded.record_arguments(id("toolu_1"), "mcptest", arguments(r#"{"city":"Bergen"}"#));
    assert_eq!(
        attach_arguments(
            call_update(Some(ToolStatus::Running), None, true),
            Some(&forwarded),
        )
        .mcp_arguments()
        .map(McpCallArguments::as_str),
        Some(r#"{"city":"Bergen"}"#)
    );
    assert_eq!(forwarded.take(&id("toolu_1"), "mcptest"), Some(rows()));
}

#[test]
fn a7_an_id_kept_again_holds_the_later_arguments_once() {
    let forwarded = ForwardedResults::new();
    forwarded.record_arguments(id("toolu_1"), "mcptest", arguments(r#"{"n":1}"#));
    forwarded.record_arguments(id("toolu_1"), "other", arguments(r#"{"n":2}"#));
    assert_eq!(forwarded.arguments_len(), 1);
    // Replacing by id drops the first server's: a take as that server finds nothing.
    assert_eq!(forwarded.take_arguments(&id("toolu_1"), "mcptest"), None);
    assert_eq!(
        forwarded
            .take_arguments(&id("toolu_1"), "other")
            .as_ref()
            .map(McpCallArguments::as_str),
        Some(r#"{"n":2}"#)
    );
    assert_eq!(forwarded.take_arguments(&id("toolu_1"), "other"), None);
}

#[test]
fn a8_past_the_bound_the_oldest_arguments_are_dropped_and_results_stay() {
    let forwarded = ForwardedResults::new();
    forwarded.record(id("toolu_result"), "mcptest", rows());
    for call in 0..=MAX_FORWARDED_RESULTS {
        forwarded.record_arguments(
            id(&format!("toolu_{call}")),
            "mcptest",
            arguments(&format!(r#"{{"n":{call}}}"#)),
        );
    }
    assert_eq!(forwarded.arguments_len(), MAX_FORWARDED_RESULTS);
    assert_eq!(forwarded.take_arguments(&id("toolu_0"), "mcptest"), None);
    assert_eq!(
        forwarded
            .take_arguments(&id("toolu_1"), "mcptest")
            .as_ref()
            .map(McpCallArguments::as_str),
        Some(r#"{"n":1}"#)
    );
    assert_eq!(forwarded.results_len(), 1);
    assert_eq!(forwarded.take(&id("toolu_result"), "mcptest"), Some(rows()));
}

#[test]
fn a10_any_update_naming_the_call_s_server_takes_its_arguments() {
    for status in [
        None,
        Some(ToolStatus::Pending),
        Some(ToolStatus::Running),
        Some(ToolStatus::Failed),
        Some(ToolStatus::Completed),
    ] {
        let forwarded = ForwardedResults::new();
        forwarded.record_arguments(id("toolu_1"), "mcptest", arguments(r#"{"city":"Oslo"}"#));
        let update = attach_arguments(call_update(status, None, true), Some(&forwarded));
        assert_eq!(
            update.mcp_arguments().map(McpCallArguments::as_str),
            Some(r#"{"city":"Oslo"}"#),
            "{status:?}"
        );
        assert_eq!(forwarded.arguments_len(), 0);
    }
}

#[test]
fn a11_an_update_naming_no_mcp_tool_or_another_server_takes_nothing() {
    let forwarded = ForwardedResults::new();
    forwarded.record_arguments(id("toolu_1"), "mcptest", arguments(r#"{"city":"Oslo"}"#));
    let unnamed = attach_arguments(
        call_update(Some(ToolStatus::Running), None, false),
        Some(&forwarded),
    );
    assert_eq!(unnamed.mcp_arguments(), None);
    let other = ToolCallUpdate::new(
        id("toolu_1"),
        None,
        None,
        Some(ToolStatus::Running),
        None,
        None,
    )
    .with_mcp_tool(McpTool::new("other", "report_rows").unwrap());
    let update = attach_arguments(other, Some(&forwarded));
    assert_eq!(update.mcp_arguments(), None);
    assert_eq!(forwarded.arguments_len(), 1);
}

#[test]
fn a12_a_second_update_gets_nothing_more() {
    let forwarded = ForwardedResults::new();
    forwarded.record_arguments(id("toolu_1"), "mcptest", arguments(r#"{"city":"Oslo"}"#));
    attach_arguments(
        call_update(Some(ToolStatus::Running), None, true),
        Some(&forwarded),
    );
    let again = attach_arguments(
        call_update(Some(ToolStatus::Completed), Some(vec![]), true),
        Some(&forwarded),
    );
    assert_eq!(again.mcp_arguments(), None);
}

#[test]
fn a14_an_update_before_the_request_is_seen_leaves_the_arguments_for_a_later_one() {
    let forwarded = ForwardedResults::new();
    let early = attach_arguments(
        call_update(Some(ToolStatus::Running), None, true),
        Some(&forwarded),
    );
    assert_eq!(early.mcp_arguments(), None);
    forwarded.record_arguments(id("toolu_1"), "mcptest", arguments(r#"{"city":"Oslo"}"#));
    let later = attach_arguments(
        call_update(Some(ToolStatus::Running), None, true),
        Some(&forwarded),
    );
    assert_eq!(
        later.mcp_arguments().map(McpCallArguments::as_str),
        Some(r#"{"city":"Oslo"}"#)
    );
    assert_eq!(forwarded.arguments_len(), 0);
}

#[test]
fn a13_an_open_without_forwarded_arguments_leaves_the_update_as_it_was() {
    let update = attach_arguments(call_update(Some(ToolStatus::Running), None, true), None);
    assert_eq!(update.mcp_arguments(), None);
    let empty = attach_arguments(
        call_update(Some(ToolStatus::Running), None, true),
        Some(&ForwardedResults::new()),
    );
    assert_eq!(empty.mcp_arguments(), None);
}

#[test]
fn s10_an_id_kept_again_holds_the_later_result_once() {
    let forwarded = ForwardedResults::new();
    forwarded.record(id("toolu_1"), "mcptest", structured("1"));
    forwarded.record(id("toolu_1"), "mcptest", structured("2"));
    assert_eq!(forwarded.results_len(), 1);
    assert_eq!(
        forwarded.take(&id("toolu_1"), "mcptest"),
        Some(structured("2"))
    );
    assert_eq!(forwarded.take(&id("toolu_1"), "mcptest"), None);
}
