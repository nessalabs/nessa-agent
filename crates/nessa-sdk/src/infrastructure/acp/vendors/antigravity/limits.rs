//! Antigravity's usage limits ([AGENT-021]): agy's error is only text, so its
//! own limit texts decide whether a failure is a limit, and one read of
//! `agy usage` decides when it can continue.
//!
//! [AGENT-021]: ../../../../../../../design/features/agents/antigravity.md

use crate::application::agent_execution::agents::{UsageLimit, UsageLimitKind, UsageLimitProvider};
use crate::infrastructure::acp::executions::usage_limit::{kept_reset, UsageLimitFrame};
use serde_json::Value;

/// agy 1.5.25's limit texts for the Gemini group, matched as prefixes of the
/// error message, with the window each names.
const GEMINI_TEXTS: &[(&str, UsageLimitKind)] = &[
    (
        "You have exhausted your quota on this model.",
        UsageLimitKind::Unspecified,
    ),
    ("5-hour usage limit reached", UsageLimitKind::FiveHour),
];

/// agy 1.5.25's limit text for the other group (Claude and GPT models inside
/// agy), which Nessa never binds: a limit, Unknown, with no read.
const OTHER_GROUP_TEXT: &str = "5-hour third-party usage limit reached";

/// The Gemini group's buckets in `agy usage`, with the window each is.
const GEMINI_BUCKETS: &[(&str, UsageLimitKind)] = &[
    ("gemini-5h", UsageLimitKind::FiveHour),
    ("gemini-weekly", UsageLimitKind::SevenDay),
];

/// Which of agy's limit texts the error carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Text {
    Gemini(UsageLimitKind),
    OtherGroup,
}

fn text(frame: &UsageLimitFrame<'_>) -> Option<Text> {
    let message = frame.message?.trim_start();
    if message.starts_with(OTHER_GROUP_TEXT) {
        return Some(Text::OtherGroup);
    }
    GEMINI_TEXTS
        .iter()
        .find(|(prefix, _)| message.starts_with(prefix))
        .map(|(_, kind)| Text::Gemini(*kind))
}

fn provider() -> UsageLimitProvider {
    UsageLimitProvider::of(nessa_types::agents::AgentId::ANTIGRAVITY)
}

/// Whether the failure is agy's Gemini limit, which the usage read times.
pub(super) fn reads_usage(frame: &UsageLimitFrame<'_>) -> bool {
    matches!(text(frame), Some(Text::Gemini(_)))
}

/// The limit a failure is, from agy's text and, once read, its usage.
pub(super) fn usage_limit(frame: &UsageLimitFrame<'_>) -> Option<UsageLimit> {
    let diagnostic = frame.message.map(|message| {
        crate::application::agent_execution::agents::ProviderDiagnostic::new(message.to_owned())
    });
    let named = match text(frame)? {
        Text::OtherGroup => {
            return Some(UsageLimit::unknown(
                provider(),
                UsageLimitKind::FiveHour,
                diagnostic,
            ))
        }
        Text::Gemini(kind) => kind,
    };
    let reset = frame
        .usage
        .zip(frame.now_ms)
        .and_then(|(usage, now_ms)| latest_reset(usage, now_ms));
    Some(match reset {
        Some((kind, resets_at_ms)) => {
            UsageLimit::timed_reset(provider(), kind, resets_at_ms, diagnostic)
        }
        None => UsageLimit::unknown(provider(), named, diagnostic),
    })
}

/// The later reset of the Gemini windows at zero, and that window's kind.
/// `None` (Unknown) when no Gemini window is at zero, any of them has no
/// reported reset, or the later reset is not after `now_ms`.
fn latest_reset(usage: &Value, now_ms: u64) -> Option<(UsageLimitKind, u64)> {
    let buckets = usage
        .pointer("/command/data/groups")?
        .as_array()?
        .iter()
        .filter_map(|group| group.get("buckets")?.as_array())
        .flatten();
    let mut latest: Option<(UsageLimitKind, u64)> = None;
    for bucket in buckets {
        let Some((_, kind)) = GEMINI_BUCKETS
            .iter()
            .find(|(id, _)| bucket.get("id").and_then(Value::as_str) == Some(id))
        else {
            continue;
        };
        let remaining = match bucket.get("remaining_fraction") {
            None => 0.0,
            Some(value) => value.as_f64()?,
        };
        if remaining != 0.0 {
            continue;
        }
        let reset = bucket
            .get("reset_time")
            .and_then(Value::as_str)
            .and_then(instant_ms)?;
        if latest.is_none_or(|(_, at)| reset > at) {
            latest = Some((*kind, reset));
        }
    }
    let (kind, at) = latest?;
    (at > now_ms).then_some((kind, at))
}

/// An RFC 3339 instant inside the kept window, in Unix milliseconds. agy's
/// `1970-01-01T00:00:00Z` (no reported reset) falls outside it.
fn instant_ms(text: &str) -> Option<u64> {
    let at = chrono::DateTime::parse_from_rfc3339(text).ok()?;
    kept_reset(u64::try_from(at.timestamp_millis()).ok()?)
}

#[cfg(test)]
#[path = "../../../../../tests/infrastructure/acp/vendors/antigravity_limits.rs"]
mod tests;
