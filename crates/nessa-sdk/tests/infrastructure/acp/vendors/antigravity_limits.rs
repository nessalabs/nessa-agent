use super::*;
use crate::application::agent_execution::agents::UsageLimitRecovery;
use serde_json::json;

/// Unix milliseconds for 2026-12-07T12:00:00Z.
const NOW: u64 = 1_796_644_800_000;
/// 2026-12-07T16:00:09Z and 2026-12-14T00:16:12Z.
const FIVE_HOUR: u64 = 1_796_659_209_000;
const WEEKLY: u64 = 1_797_207_372_000;

fn usage(gemini_5h: f64, five_hour_reset: &str, weekly: f64, weekly_reset: &str) -> Value {
    json!({"command": {"name": "usage", "data": {"groups": [
        {"name": "Gemini Models", "buckets": [
            {"id": "gemini-weekly", "window": "weekly", "remaining_fraction": weekly, "reset_time": weekly_reset},
            {"id": "gemini-5h", "window": "5h", "remaining_fraction": gemini_5h, "reset_time": five_hour_reset}
        ]},
        {"name": "Claude and GPT models", "buckets": [
            {"id": "3p-weekly", "window": "weekly", "remaining_fraction": 0, "reset_time": "1970-01-01T00:00:00Z"},
            {"id": "3p-5h", "window": "5h", "remaining_fraction": 0, "reset_time": "1970-01-01T00:00:00Z"}
        ]}
    ]}}})
}

fn read(message: &str, usage: Option<&Value>) -> Option<UsageLimit> {
    usage_limit(&UsageLimitFrame {
        code: -32603,
        message: Some(message),
        data: None,
        observed: None,
        usage,
        now_ms: usage.map(|_| NOW),
    })
}

fn wants_read(message: &str) -> bool {
    reads_usage(&UsageLimitFrame {
        code: -32603,
        message: Some(message),
        data: None,
        observed: None,
        usage: None,
        now_ms: None,
    })
}

const QUOTA: &str = "You have exhausted your quota on this model.";
const FIVE: &str = "5-hour usage limit reached";
const OTHER: &str = "5-hour third-party usage limit reached";

#[test]
fn spec_agent_021_antigravity_limit_plain_failure_only_agy_limit_texts_are_limits() {
    assert!(read("model not found", None).is_none());
    assert!(read("RESOURCE_EXHAUSTED quota", None).is_none());
    assert!(!wants_read("model not found"));
    assert!(read(QUOTA, None).is_some());
    assert!(read(
        &format!("{FIVE}. Upgrade to a Google AI plan for higher usage limits."),
        None
    )
    .is_some());
    assert!(wants_read(QUOTA) && wants_read(FIVE));
}

#[test]
fn spec_agent_021_antigravity_limit_third_party_text_is_unknown_with_no_read() {
    assert!(!wants_read(OTHER));
    let limit = read(OTHER, None).unwrap();
    assert_eq!(limit.recovery(), UsageLimitRecovery::Unknown);
    assert_eq!(limit.kind(), UsageLimitKind::FiveHour);
}

#[test]
fn spec_agent_021_antigravity_limit_timed_the_later_gemini_reset_wins() {
    let both = usage(0.0, "2026-12-07T16:00:09Z", 0.0, "2026-12-14T00:16:12Z");
    let limit = read(QUOTA, Some(&both)).unwrap();
    assert_eq!(limit.recovery(), UsageLimitRecovery::TimedReset);
    assert_eq!(limit.resets_at_ms(), Some(WEEKLY));
    assert_eq!(limit.kind(), UsageLimitKind::SevenDay);

    let five = usage(0.0, "2026-12-07T16:00:09Z", 0.4, "2026-12-14T00:16:12Z");
    let limit = read(FIVE, Some(&five)).unwrap();
    assert_eq!(limit.resets_at_ms(), Some(FIVE_HOUR));
    assert_eq!(limit.kind(), UsageLimitKind::FiveHour);
}

#[test]
fn spec_agent_021_antigravity_limit_unknown_reset_stays_unknown() {
    let unreported = usage(0.0, "2026-12-07T16:00:09Z", 0.0, "1970-01-01T00:00:00Z");
    let limit = read(QUOTA, Some(&unreported)).unwrap();
    assert_eq!(limit.recovery(), UsageLimitRecovery::Unknown);
    assert_eq!(limit.resets_at_ms(), None);
}

#[test]
fn spec_agent_021_antigravity_limit_no_window_at_zero_is_unknown() {
    let refreshed = usage(0.0001, "2026-12-07T16:00:09Z", 0.9, "2026-12-14T00:16:12Z");
    let limit = read(FIVE, Some(&refreshed)).unwrap();
    assert_eq!(limit.recovery(), UsageLimitRecovery::Unknown);
    assert_eq!(limit.kind(), UsageLimitKind::FiveHour);
}

#[test]
fn spec_agent_021_antigravity_limit_past_reset_is_unknown() {
    let past = usage(0.0, "2026-12-07T11:00:00Z", 0.5, "2026-12-14T00:16:12Z");
    let limit = read(QUOTA, Some(&past)).unwrap();
    assert_eq!(limit.recovery(), UsageLimitRecovery::Unknown);
}

#[test]
fn spec_agent_021_antigravity_limit_read_fails_the_other_group_never_counts() {
    let gemini_free = usage(0.5, "2026-12-07T16:00:09Z", 0.5, "2026-12-14T00:16:12Z");
    assert_eq!(
        read(QUOTA, Some(&gemini_free)).unwrap().recovery(),
        UsageLimitRecovery::Unknown
    );
    let unreadable = json!({"status": "ERROR"});
    assert_eq!(
        read(QUOTA, Some(&unreadable)).unwrap().recovery(),
        UsageLimitRecovery::Unknown
    );
}

#[test]
fn the_recorded_usage_answer_reads() {
    let recorded: Value = serde_json::from_str(include_str!(
        "../../../../../../verification/agents/recordings/antigravity-usage-1.5.25.json"
    ))
    .unwrap();
    assert_eq!(
        read(QUOTA, Some(&recorded)).unwrap().recovery(),
        UsageLimitRecovery::Unknown,
        "nothing is at zero in the recorded answer"
    );
}

#[test]
fn the_upgrade_link_rule_is_the_wire_pattern() {
    let cases: Value = serde_json::from_str(include_str!(
        "../../../../../../protocol/product/samples/upgrade-urls.json"
    ))
    .unwrap();
    for (key, kept) in [("kept", true), ("refused", false)] {
        for url in cases[key].as_array().unwrap() {
            let url = url.as_str().unwrap();
            assert_eq!(
                crate::application::agent_execution::agents::AccountPlan::upgrade_url_kept(url),
                kept,
                "{url}"
            );
        }
    }
}

#[test]
fn a_bucket_without_remaining_fraction_is_spent() {
    let mut answer = usage(1.0, "2026-12-07T16:00:09Z", 1.0, "2026-12-14T00:16:12Z");
    let buckets = answer
        .pointer_mut("/command/data/groups/0/buckets")
        .and_then(Value::as_array_mut)
        .unwrap();
    for bucket in buckets.iter_mut() {
        if bucket["id"] == "gemini-5h" {
            bucket.as_object_mut().unwrap().remove("remaining_fraction");
        }
    }
    let limit = read(QUOTA, Some(&answer)).unwrap();
    assert_eq!(limit.recovery(), UsageLimitRecovery::TimedReset);
    assert_eq!(limit.resets_at_ms(), Some(FIVE_HOUR));
}
