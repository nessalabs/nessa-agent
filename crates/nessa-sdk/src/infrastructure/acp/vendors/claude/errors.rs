//! How Claude's harness reports a sign-in failure and a usage limit.
//!
//! Claude ACP 0.76.0 fails a turn whose assistant message carries Agent SDK
//! 0.3.257's `error: "authentication_failed"` (an expired or revoked OAuth
//! login) or `"oauth_org_not_allowed"` with `-32603` and `data.errorKind` set
//! to that value. It forwards `usage_update._meta["_claude/rateLimit"]` from
//! the Agent SDK, which a usage limit on the same turn is merged with.

use crate::application::agent_execution::agents::{
    ProviderDiagnostic, UsageLimit, UsageLimitKind, UsageLimitProvider,
};
use crate::infrastructure::acp::executions::usage_limit::{ObservedRateLimit, UsageLimitFrame};
use serde_json::Value;

/// The `usage_update._meta` key Claude's rate-limit report arrives under.
pub(super) const RATE_LIMIT_META: &str = "_claude/rateLimit";

/// Agent SDK 0.3.257 `SDKAssistantMessageError` values that a new sign-in fixes.
const CLAUDE_SIGN_IN_KINDS: &[&str] = &["authentication_failed", "oauth_org_not_allowed"];

/// Unix milliseconds for 2024-01-01T00:00:00Z.
const EARLIEST_RESET_MS: u64 = 1_704_067_200_000;

/// Unix milliseconds for 2100-01-01T00:00:00Z.
const LATEST_RESET_MS: u64 = 4_102_444_800_000;

/// A number below this is Unix seconds. At and above it, Unix milliseconds.
const MILLISECOND_THRESHOLD: u64 = 100_000_000_000;

const WINDOW_PREFIXES: &[&str] = &["You've hit your", "You've reached your"];

/// The rest of SDK 0.3.257 `USAGE_LIMIT_ERROR_PREFIXES`. These need a person.
const ACTION_PREFIXES: &[&str] = &[
    "You're out of usage credits",
    "Your org is out of usage · add funds to continue",
    "Your org is out of usage · contact your admin",
    "Your seat type doesn't include usage credits",
    "Your seat type doesn't include usage",
    "Your usage allocation has been disabled by your admin",
    "Your group's usage limit is set to $0",
    "Fable 5 requires usage credits",
    "You're out of extra usage",
    "Your seat type doesn't include extra usage",
];

const USER_ACTION_REASONS: &[&str] = &[
    "overage_not_provisioned",
    "org_level_disabled",
    "org_level_disabled_until",
    "out_of_credits",
    "seat_tier_level_disabled",
    "member_level_disabled",
    "seat_tier_zero_credit_limit",
    "group_zero_credit_limit",
    "member_zero_credit_limit",
    "org_service_level_disabled",
    "no_limits_configured",
];

pub(super) fn sign_in(code: i64, data: Option<&Value>) -> bool {
    code == -32603 && claude_sign_in(data)
}

pub(super) fn usage_limit(frame: &UsageLimitFrame<'_>) -> Option<UsageLimit> {
    claude_limit(
        frame.code,
        frame.message,
        frame.data,
        frame.observed,
        frame.message.map(ProviderDiagnostic::new),
    )
}

fn claude_sign_in(data: Option<&Value>) -> bool {
    data.and_then(|value| value.get("errorKind"))
        .and_then(Value::as_str)
        .is_some_and(|kind| CLAUDE_SIGN_IN_KINDS.contains(&kind))
}
fn claude_limit(
    code: i64,
    message: Option<&str>,
    data: Option<&Value>,
    observed: Option<&ObservedRateLimit>,
    diagnostic: Option<ProviderDiagnostic>,
) -> Option<UsageLimit> {
    let error_kind = data
        .and_then(|value| value.get("errorKind"))
        .and_then(Value::as_str);
    let meta = observed.and_then(|observed| observed.reported.as_ref());
    if error_kind == Some("billing_error") || error_kind == Some("account_on_hold") {
        return Some(UsageLimit::user_action(
            UsageLimitProvider::of(nessa_types::agents::AgentId::CLAUDE),
            UsageLimitKind::Unspecified,
            diagnostic,
        ));
    }
    if error_kind == Some("rate_limit") {
        return Some(merge_claude(meta, diagnostic));
    }
    if error_kind.is_some() || code != -32603 {
        return None;
    }
    let message = message?;
    if ACTION_PREFIXES
        .iter()
        .any(|prefix| message.starts_with(prefix))
    {
        return Some(UsageLimit::user_action(
            UsageLimitProvider::of(nessa_types::agents::AgentId::CLAUDE),
            UsageLimitKind::Unspecified,
            diagnostic,
        ));
    }
    if WINDOW_PREFIXES
        .iter()
        .any(|prefix| message.starts_with(prefix))
    {
        return Some(merge_claude(meta, diagnostic));
    }
    None
}

fn merge_claude(meta: Option<&Value>, diagnostic: Option<ProviderDiagnostic>) -> UsageLimit {
    let Some(meta) = meta else {
        return UsageLimit::unknown(
            UsageLimitProvider::of(nessa_types::agents::AgentId::CLAUDE),
            UsageLimitKind::Unspecified,
            diagnostic,
        );
    };
    if user_action_meta(meta) {
        return UsageLimit::user_action(
            UsageLimitProvider::of(nessa_types::agents::AgentId::CLAUDE),
            kind_of(meta.get("rateLimitType").and_then(Value::as_str)),
            diagnostic,
        );
    }
    let mut candidates = Vec::new();
    if meta.get("status").and_then(Value::as_str) == Some("rejected") {
        candidates.push((
            kind_of(meta.get("rateLimitType").and_then(Value::as_str)),
            meta.get("resetsAt"),
        ));
    }
    if meta.get("overageStatus").and_then(Value::as_str) == Some("rejected") {
        candidates.push((UsageLimitKind::Overage, meta.get("overageResetsAt")));
    }
    let parsed: Vec<(UsageLimitKind, u64)> = candidates
        .into_iter()
        .filter_map(|(kind, instant)| absolute_reset_ms(instant).map(|instant| (kind, instant)))
        .collect();
    if let Some((kind, resets_at_ms)) = parsed.into_iter().max_by_key(|(_, instant)| *instant) {
        return UsageLimit::timed_reset(
            UsageLimitProvider::of(nessa_types::agents::AgentId::CLAUDE),
            kind,
            resets_at_ms,
            diagnostic,
        );
    }
    if meta.get("status").and_then(Value::as_str) == Some("rejected")
        || meta.get("overageStatus").and_then(Value::as_str) == Some("rejected")
    {
        return UsageLimit::unknown(
            UsageLimitProvider::of(nessa_types::agents::AgentId::CLAUDE),
            kind_of(meta.get("rateLimitType").and_then(Value::as_str)),
            diagnostic,
        );
    }
    UsageLimit::unknown(
        UsageLimitProvider::of(nessa_types::agents::AgentId::CLAUDE),
        UsageLimitKind::Unspecified,
        diagnostic,
    )
}

fn user_action_meta(meta: &Value) -> bool {
    meta.get("errorCode").and_then(Value::as_str) == Some("credits_required")
        || meta
            .get("overageDisabledReason")
            .and_then(Value::as_str)
            .is_some_and(|reason| USER_ACTION_REASONS.contains(&reason))
}

fn kind_of(value: Option<&str>) -> UsageLimitKind {
    match value {
        Some("five_hour") => UsageLimitKind::FiveHour,
        Some("seven_day" | "seven_day_overage_included") => UsageLimitKind::SevenDay,
        Some("seven_day_opus" | "seven_day_sonnet") => UsageLimitKind::ModelSpecific,
        Some("overage") => UsageLimitKind::Overage,
        _ => UsageLimitKind::Unspecified,
    }
}

fn absolute_reset_ms(value: Option<&Value>) -> Option<u64> {
    let number = value?
        .as_u64()
        .or_else(|| value?.as_i64().and_then(|value| u64::try_from(value).ok()))?;
    if number == 0 {
        return None;
    }
    let millis = if number < MILLISECOND_THRESHOLD {
        number.checked_mul(1000)?
    } else {
        number
    };
    (EARLIEST_RESET_MS..=LATEST_RESET_MS)
        .contains(&millis)
        .then_some(millis)
}
