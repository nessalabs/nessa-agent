use super::*;
use crate::profile::AcpProfile;
use crate::vendors::claude::sessions::profile::ClaudeProfile;
use nessa_agent_domain::agent_execution::executions::UsageCost;
use nessa_agent_ports::agent_execution::providers::ApprovalMode;
use serde_json::json;

#[test]
fn turn_usage_merges_usage_updates_with_prompt_reply_or_settles_without_reply_usage() {
    let mut turn = TurnUsage::new();
    turn.observe(&reported_usage(&json!({
        "used": 12_000,
        "size": 200_000,
        "cost": {"amount": "0.021", "currency": "USD"}
    })));
    turn.observe(&reported_usage(&json!({
        "used": 19_500,
        "size": 200_000,
        "cost": {"amount": "0.038", "currency": "USD"}
    })));

    let with_deltas = turn.clone().settle(
        42,
        9_000,
        Some(&reported_usage(&json!({
            "usage": {
                "inputTokens": 450,
                "outputTokens": 120,
                "thoughtTokens": 30,
                "cachedReadTokens": 300
            }
        }))),
    );
    let usage = with_deltas.expect("settled usage");
    assert_eq!(usage.prompt_id(), 42);
    assert_eq!(usage.at_ms(), 9_000);
    assert_eq!(usage.input(), Some(450));
    assert_eq!(usage.output(), Some(120));
    assert_eq!(usage.reasoning(), Some(30));
    assert_eq!(usage.cache_read(), Some(300));
    assert_eq!(usage.context_used(), Some(19_500));
    assert_eq!(usage.context_size(), Some(200_000));
    assert_eq!(usage.cost().map(UsageCost::amount), Some("0.038"));
    assert_eq!(usage.cost().map(UsageCost::currency), Some("USD"));

    let without_reply_usage = turn
        .settle(
            42,
            9_500,
            Some(&reported_usage(&json!({"stopReason": "end_turn"}))),
        )
        .expect("context and cost still settle");
    assert_eq!(without_reply_usage.input(), None);
    assert_eq!(without_reply_usage.context_used(), Some(19_500));
    assert_eq!(without_reply_usage.context_size(), Some(200_000));
    assert_eq!(
        without_reply_usage.cost().map(UsageCost::amount),
        Some("0.038")
    );
}

#[test]
fn claude_profile_populates_tool_name_for_builtin_and_mcp_tool_calls() {
    let mut claude = ClaudeProfile::new(None, ApprovalMode::Ask, None);
    let claude_update = claude
        .tool_call(&json!({
            "toolCallId": "c-1",
            "kind": "read",
            "_meta": {"claudeCode": {"toolName": "Read"}},
            "rawInput": {"file_path": "a.rs"}
        }))
        .unwrap();
    assert_eq!(claude_update.tool_name(), Some("Read"));

    let meta_frame = json!({
        "_meta": {
            "claudeCode": {
                "usage": {
                    "inputTokens": 99,
                    "outputTokens": 11
                }
            }
        }
    });
    let with_seam = reported_usage_with_meta(&meta_frame, claude.errors().own_metadata());
    let settled_seam = TurnUsage::new().settle(7, 1_000, Some(&with_seam)).unwrap();
    assert_eq!(settled_seam.input(), Some(99));
    assert_eq!(settled_seam.output(), Some(11));

    let without_seam = reported_usage(&meta_frame);
    assert!(TurnUsage::new()
        .settle(7, 1_000, Some(&without_seam))
        .is_none());
}
