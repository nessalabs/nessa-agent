//! What a usage limit is read from: the prompt error and anything the agent
//! reported about its limits earlier on the same turn. Each agent's
//! [`ErrorReading`](crate::infrastructure::acp::wire::ErrorReading) reads them; a
//! plain ACP agent reports none.

use serde_json::Value;

/// What the worker saw on this turn before the prompt settled.
#[derive(Clone, Debug, Default)]
pub(crate) struct ObservedRateLimit {
    /// The agent's own rate-limit report, when a usage update carried one
    /// ([`ErrorReading::rate_limit_report`](crate::infrastructure::acp::wire::ErrorReading::rate_limit_report)).
    pub reported: Option<Value>,
}

/// The RPC error plus any rate-limit object observed on the same turn.
pub(crate) struct UsageLimitFrame<'a> {
    pub code: i64,
    pub message: Option<&'a str>,
    pub data: Option<&'a Value>,
    pub observed: Option<&'a ObservedRateLimit>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::agent_execution::agents::{
        UsageLimit, UsageLimitKind, UsageLimitProvider,
    };
    use crate::infrastructure::acp::vendors::{claude::Claude, codex::Codex};
    use crate::infrastructure::acp::wire::{ErrorReading, StandardAcp};
    use serde_json::json;

    fn frame<'a>(
        code: i64,
        message: Option<&'a str>,
        data: Option<&'a Value>,
        observed: Option<&'a ObservedRateLimit>,
    ) -> UsageLimitFrame<'a> {
        UsageLimitFrame {
            code,
            message,
            data,
            observed,
        }
    }

    fn claude(frame: UsageLimitFrame<'_>) -> Option<UsageLimit> {
        Claude.usage_limit(&frame)
    }

    fn codex(frame: UsageLimitFrame<'_>) -> Option<UsageLimit> {
        Codex.usage_limit(&frame)
    }

    #[test]
    fn codex_usage_limit_is_unknown_and_keeps_no_invented_reset() {
        let data = json!({"codexErrorInfo": "usageLimitExceeded", "message": "limit"});
        let limit = codex(frame(-32603, Some("limit"), Some(&data), None)).unwrap();
        assert_eq!(
            limit.provider(),
            UsageLimitProvider::of(nessa_types::agents::AgentId::Codex)
        );
        assert_eq!(
            limit.recovery(),
            crate::application::agent_execution::agents::UsageLimitRecovery::Unknown
        );
        assert_eq!(limit.resets_at_ms(), None);
    }

    #[test]
    fn codex_will_retry_and_other_codes_are_not_usage_limits() {
        for data in [
            json!({"codexErrorInfo": "usageLimitExceeded", "willRetry": true}),
            json!({"codexErrorInfo": "rateLimitExceeded"}),
            json!({"codexErrorInfo": "sessionBudgetExceeded"}),
            json!({"codexErrorInfo": "contextWindowExceeded"}),
            json!({"codexErrorInfo": {"responseTooManyFailedAttempts": {"httpStatusCode": 429}}}),
            json!({"codexErrorInfo": "serverOverloaded"}),
        ] {
            assert!(
                codex(frame(-32603, Some("no"), Some(&data), None)).is_none(),
                "{data}"
            );
        }
    }

    #[test]
    fn claude_rejected_window_keeps_the_later_reset_and_seconds() {
        let meta = json!({
            "status": "rejected",
            "rateLimitType": "five_hour",
            "resetsAt": 1_800_000_000,
            "overageStatus": "rejected",
            "overageResetsAt": 1_800_000_000_000_u64
        });
        let observed = ObservedRateLimit {
            reported: Some(meta),
        };
        let data = json!({"errorKind": "rate_limit"});
        let limit = claude(frame(-32603, Some("slow"), Some(&data), Some(&observed))).unwrap();
        assert_eq!(limit.kind(), UsageLimitKind::Overage);
        assert_eq!(limit.resets_at_ms(), Some(1_800_000_000_000));
    }

    #[test]
    fn claude_credits_and_billing_never_keep_a_reset() {
        let meta = json!({
            "status": "rejected",
            "resetsAt": 1_800_000_000_000_u64,
            "errorCode": "credits_required"
        });
        let observed = ObservedRateLimit {
            reported: Some(meta),
        };
        let data = json!({"errorKind": "rate_limit"});
        let limit = claude(frame(-32603, Some("buy"), Some(&data), Some(&observed))).unwrap();
        assert_eq!(
            limit.recovery(),
            crate::application::agent_execution::agents::UsageLimitRecovery::UserAction
        );
        assert_eq!(limit.resets_at_ms(), None);

        let billing = json!({"errorKind": "billing_error"});
        let held = json!({"errorKind": "account_on_hold"});
        for data in [&billing, &held] {
            let limit = claude(frame(-32603, Some("pay"), Some(data), Some(&observed))).unwrap();
            assert_eq!(limit.resets_at_ms(), None);
        }
    }

    #[test]
    fn synthetic_window_prefix_can_merge_and_action_prefixes_cannot() {
        let meta = json!({"status": "rejected", "rateLimitType": "seven_day", "resetsAt": 1_800_000_000_000_u64});
        let observed = ObservedRateLimit {
            reported: Some(meta),
        };
        let window = claude(frame(
            -32603,
            Some("You've hit your weekly limit"),
            None,
            Some(&observed),
        ))
        .unwrap();
        assert_eq!(window.resets_at_ms(), Some(1_800_000_000_000));
        let action = claude(frame(
            -32603,
            Some("Your org is out of usage · add funds to continue"),
            None,
            Some(&observed),
        ))
        .unwrap();
        assert_eq!(action.resets_at_ms(), None);
        assert!(claude(frame(
            -32603,
            Some("something else failed"),
            None,
            Some(&observed)
        ))
        .is_none());
        assert!(claude(frame(
            -32001,
            Some("You've hit your weekly limit"),
            None,
            None
        ))
        .is_none());
    }

    #[test]
    fn warnings_do_not_become_a_timed_reset_without_a_terminal_signal() {
        let meta = json!({"status": "allowed_warning", "resetsAt": 1_800_000_000_000_u64});
        let observed = ObservedRateLimit {
            reported: Some(meta),
        };
        assert!(claude(frame(-32603, Some("ok"), None, Some(&observed))).is_none());
    }

    #[test]
    fn the_published_reset_bounds_are_inclusive() {
        let earliest = json!({
            "status": "rejected",
            "rateLimitType": "five_hour",
            "resetsAt": 1_704_067_200_000_u64
        });
        let latest = json!({
            "status": "rejected",
            "rateLimitType": "five_hour",
            "resetsAt": 4_102_444_800_000_u64
        });
        let past = json!({
            "status": "rejected",
            "rateLimitType": "five_hour",
            "resetsAt": 4_102_444_800_001_u64
        });
        let data = json!({"errorKind": "rate_limit"});
        for (meta, kept) in [
            (earliest, Some(1_704_067_200_000)),
            (latest, Some(4_102_444_800_000)),
        ] {
            let observed = ObservedRateLimit {
                reported: Some(meta),
            };
            let limit = claude(frame(-32603, None, Some(&data), Some(&observed))).unwrap();
            assert_eq!(
                limit.recovery(),
                crate::application::agent_execution::agents::UsageLimitRecovery::TimedReset
            );
            assert_eq!(limit.resets_at_ms(), kept);
        }
        let observed = ObservedRateLimit {
            reported: Some(past),
        };
        let limit = claude(frame(-32603, None, Some(&data), Some(&observed))).unwrap();
        assert_eq!(
            limit.recovery(),
            crate::application::agent_execution::agents::UsageLimitRecovery::Unknown
        );
        assert_eq!(limit.resets_at_ms(), None);
    }

    #[test]
    fn a_rejected_window_without_a_parseable_reset_stays_unknown() {
        let meta = json!({"status": "rejected", "rateLimitType": "five_hour", "resetsAt": 1});
        let observed = ObservedRateLimit {
            reported: Some(meta),
        };
        let data = json!({"errorKind": "rate_limit"});
        let limit = claude(frame(-32603, None, Some(&data), Some(&observed))).unwrap();
        assert_eq!(
            limit.recovery(),
            crate::application::agent_execution::agents::UsageLimitRecovery::Unknown
        );
        assert_eq!(limit.kind(), UsageLimitKind::FiveHour);
    }

    #[test]
    fn another_profiles_matching_text_is_not_a_usage_limit() {
        let codex_data = json!({"codexErrorInfo": "usageLimitExceeded"});
        let claude_data = json!({"errorKind": "rate_limit"});
        let codex_frame = || frame(-32603, Some("limit"), Some(&codex_data), None);
        let claude_frame = || {
            frame(
                -32603,
                Some("You've hit your weekly limit"),
                Some(&claude_data),
                None,
            )
        };
        assert!(StandardAcp.usage_limit(&codex_frame()).is_none());
        assert!(StandardAcp.usage_limit(&claude_frame()).is_none());
        assert!(claude(codex_frame()).is_none());
        assert!(codex(claude_frame()).is_none());
        assert!(codex(codex_frame()).is_some());
        assert!(claude(claude_frame()).is_some());
    }
}
