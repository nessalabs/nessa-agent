use super::{reported_usage, reported_usage_with_meta, TurnUsage};
use crate::profile::AcpProfile;
use crate::vendors::claude::sessions::profile::ClaudeProfile;
use nessa_agent_domain::agent_execution::executions::UsageCost;
use nessa_agent_ports::agent_execution::providers::ApprovalMode;
use serde_json::json;

#[test]
fn turn_usage_merges_usage_updates_with_prompt_reply_or_settles_without_reply_usage() {
    let mut turn = TurnUsage::new();
    turn.observe(&reported_usage(
        &json!({"used": 12_000, "size": 200_000, "cost": {"amount": "0.021", "currency": "USD"}}),
    ));
    turn.observe(&reported_usage(
        &json!({"used": 19_500, "size": 200_000, "cost": {"amount": "0.038", "currency": "USD"}}),
    ));

    let reply = reported_usage(
        &json!({"usage": {"inputTokens": 450, "outputTokens": 120, "thoughtTokens": 30, "cachedReadTokens": 300}}),
    );
    let usage = turn.clone().settle(42, 9_000, Some(&reply)).unwrap();
    assert_eq!((usage.prompt_id(), usage.at_ms()), (42, 9_000));
    assert_eq!(
        (
            usage.input(),
            usage.output(),
            usage.reasoning(),
            usage.cache_read()
        ),
        (Some(450), Some(120), Some(30), Some(300)),
    );
    assert_eq!(
        (usage.context_used(), usage.context_size()),
        (Some(19_500), Some(200_000))
    );
    assert_eq!(
        usage.cost().map(|c| (c.amount(), c.currency())),
        Some(("0.038", "USD"))
    );

    let no_tokens = turn
        .settle(
            42,
            9_500,
            Some(&reported_usage(&json!({"stopReason": "end_turn"}))),
        )
        .unwrap();
    assert_eq!(
        (no_tokens.input(), no_tokens.context_used()),
        (None, Some(19_500))
    );
    assert_eq!(no_tokens.cost().map(UsageCost::amount), Some("0.038"));
}

#[test]
fn claude_profile_populates_tool_name_and_reads_vendor_scoped_meta_usage() {
    let mut claude = ClaudeProfile::new(None, ApprovalMode::Ask, None);
    let frame = json!({"toolCallId": "c-1", "kind": "read", "_meta": {"claudeCode": {"toolName": "Read"}}, "rawInput": {"file_path": "a.rs"}});
    assert_eq!(claude.tool_call(&frame).unwrap().tool_name(), Some("Read"));

    let meta = json!({"_meta": {"claudeCode": {"usage": {"inputTokens": 99, "outputTokens": 11}}}});
    let with_seam = reported_usage_with_meta(&meta, claude.errors().own_metadata());
    let settled = TurnUsage::new().settle(7, 1_000, Some(&with_seam)).unwrap();
    assert_eq!((settled.input(), settled.output()), (Some(99), Some(11)));
    assert!(TurnUsage::new()
        .settle(7, 1_000, Some(&reported_usage(&meta)))
        .is_none());
}
