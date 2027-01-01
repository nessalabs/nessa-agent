//! Pure trailing `[nessa-rules: id@rev, ...]` citation parser, stripper, and admitted-snapshot validator.

/// Maximum UTF-8 byte length accepted for a cited rule identifier.
pub const MAX_CITED_RULE_ID_BYTES: usize = 64;

/// Maximum admitted rules in force for one turn (`64` project + `64` personal `all`-projects).
pub const MAX_ADMITTED_RULES_PER_TURN: usize = 128;

/// Maximum parsed rule tokens scanned from a single trailing citation line.
pub const MAX_PARSED_CITATIONS_PER_TURN: usize = 128;

const TRAILER_PREFIX: &str = "[nessa-rules:";

/// Source surface recording a verified project-rule use in `metadata.sqlite3` (`project_rule_uses`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleUseSource {
    /// Assistant turn reply `[nessa-rules: id@rev, ...]` citation validated against the turn's admitted rules.
    Turn,
    /// `ask_owner` / `ask_on_issue` assumption citing a confirmed rule revision.
    AskOwner,
    /// Decision helper screening or answer turn citing a confirmed rule revision.
    Helper,
}

impl RuleUseSource {
    /// Canonical wire and SQLite storage string (`turn | ask_owner | helper`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Turn => "turn",
            Self::AskOwner => "ask_owner",
            Self::Helper => "helper",
        }
    }

    /// Parse a stored or wire rule-use source string.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "turn" => Some(Self::Turn),
            "ask_owner" => Some(Self::AskOwner),
            "helper" => Some(Self::Helper),
            _ => None,
        }
    }
}

/// Pair of rule identifier and monotonic revision (`rev >= 1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CitedRule<Id> {
    /// Rule identifier.
    pub id: Id,
    /// Monotonic rule revision (`>= 1`).
    pub rev: u64,
}

impl<Id> CitedRule<Id> {
    /// Construct a `CitedRule` pair.
    #[must_use]
    pub const fn new(id: Id, rev: u64) -> Self {
        Self { id, rev }
    }
}

/// Output of extracting and validating a trailing `[nessa-rules: id@rev, ...]` marker on assistant text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtractedRuleCitations<'a> {
    /// Visible assistant message text with any syntactically valid trailing `[nessa-rules: ...]` line stripped.
    pub display_text: &'a str,
    /// Deduplicated `(rule_id, rev)` pairs strictly admitted for this turn, in first-seen order.
    pub verified: Vec<CitedRule<&'a str>>,
    /// Count of syntactically valid cited pairs rejected because their `id` or `rev` was not admitted.
    pub dropped_unadmitted: usize,
    /// True when a syntactically valid trailing `[nessa-rules: ...]` line was present and stripped.
    pub stripped_trailer: bool,
}

/// Filter and deduplicate `parsed` rule citations against `admitted` into `out` with zero heap allocation.
///
/// Soundness, deduplication, and revision strictness are proved by
/// `proof_atrace_004_admitted_filter_sound`.
#[must_use]
pub fn filter_admitted_into<Id, AdmittedId>(
    parsed: &[CitedRule<Id>],
    admitted: &[CitedRule<AdmittedId>],
    out: &mut [CitedRule<Id>],
) -> (usize, usize)
where
    Id: Copy + Eq + PartialEq<AdmittedId>,
{
    let mut kept = 0usize;
    let mut dropped = 0usize;

    for candidate in parsed {
        if candidate.rev == 0 {
            dropped = dropped.saturating_add(1);
            continue;
        }
        let is_admitted = admitted
            .iter()
            .any(|rule| candidate.id == rule.id && candidate.rev == rule.rev);
        if !is_admitted {
            dropped = dropped.saturating_add(1);
            continue;
        }
        let already_kept = out[..kept]
            .iter()
            .any(|existing| existing.id == candidate.id && existing.rev == candidate.rev);
        if !already_kept && kept < out.len() {
            out[kept] = *candidate;
            kept += 1;
        }
    }

    (kept, dropped)
}

/// Filter and deduplicate `parsed` rule citations against `admitted`, returning `(verified, dropped_count)`.
#[must_use]
pub fn filter_admitted_citations<Id, AdmittedId>(
    parsed: &[CitedRule<Id>],
    admitted: &[CitedRule<AdmittedId>],
) -> (Vec<CitedRule<Id>>, usize)
where
    Id: Copy + Eq + PartialEq<AdmittedId>,
{
    let Some(&first) = parsed.first() else {
        return (Vec::new(), 0);
    };
    let cap = parsed.len().min(admitted.len());
    if cap == 0 {
        return (Vec::new(), parsed.len());
    }
    let mut buf = vec![first; cap];
    let (kept, dropped) = filter_admitted_into(parsed, admitted, &mut buf);
    buf.truncate(kept);
    (buf, dropped)
}

fn is_valid_rule_id(raw: &str) -> bool {
    if raw.is_empty() || raw.len() > MAX_CITED_RULE_ID_BYTES {
        return false;
    }
    raw.bytes()
        .all(|byte| byte.is_ascii_graphic() && !matches!(byte, b'[' | b']' | b',' | b'@' | b'`'))
}

fn parse_rev(raw: &str) -> Option<u64> {
    if raw.is_empty() || !raw.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let rev = raw.parse::<u64>().ok()?;
    (rev >= 1).then_some(rev)
}

fn parse_trailer_items<'a>(
    inner: &'a str,
    out: &mut [CitedRule<&'a str>; MAX_PARSED_CITATIONS_PER_TURN],
) -> Option<usize> {
    if inner
        .bytes()
        .any(|byte| matches!(byte, b'[' | b']' | b'\r' | b'\n'))
    {
        return None;
    }
    let trimmed = inner.trim_matches([' ', '\t']);
    if trimmed.is_empty() {
        return None;
    }

    let mut count = 0usize;
    for token in trimmed.split(',') {
        let item = token.trim_matches([' ', '\t']);
        if item.is_empty() {
            return None;
        }
        let (raw_id, raw_rev) = item.split_once('@')?;
        if !is_valid_rule_id(raw_id) {
            return None;
        }
        let rev = parse_rev(raw_rev)?;
        if count >= MAX_PARSED_CITATIONS_PER_TURN {
            return None;
        }
        out[count] = CitedRule::new(raw_id, rev);
        count += 1;
    }
    (count > 0).then_some(count)
}

/// Strip a syntactically valid trailing `[nessa-rules: id@rev, ...]` line from `assistant_text`
/// and return deduplicated citations strictly validated against `admitted_rules`.
///
/// When the marker is absent, inline in prose, followed by non-whitespace text, or syntactically
/// malformed, `display_text` equals `assistant_text` unchanged with zero allocations.
#[must_use]
pub fn extract_rule_citations<'a, AdmittedId>(
    assistant_text: &'a str,
    admitted_rules: &[CitedRule<AdmittedId>],
) -> ExtractedRuleCitations<'a>
where
    &'a str: PartialEq<AdmittedId>,
{
    let trimmed_end = assistant_text.trim_end_matches([' ', '\t', '\r', '\n']);
    if !trimmed_end.ends_with(']') {
        return ExtractedRuleCitations {
            display_text: assistant_text,
            verified: Vec::new(),
            dropped_unadmitted: 0,
            stripped_trailer: false,
        };
    }

    let line_start = trimmed_end.rfind('\n').map_or(0, |idx| idx + 1);
    let final_line = &trimmed_end[line_start..];
    let final_line_trimmed = final_line.trim_start_matches([' ', '\t']);
    if !final_line_trimmed.starts_with(TRAILER_PREFIX) || !final_line_trimmed.ends_with(']') {
        return ExtractedRuleCitations {
            display_text: assistant_text,
            verified: Vec::new(),
            dropped_unadmitted: 0,
            stripped_trailer: false,
        };
    }

    let inner = &final_line_trimmed[TRAILER_PREFIX.len()..final_line_trimmed.len() - 1];
    let mut parsed_buf = [CitedRule::new("", 0); MAX_PARSED_CITATIONS_PER_TURN];
    let Some(parsed_len) = parse_trailer_items(inner, &mut parsed_buf) else {
        return ExtractedRuleCitations {
            display_text: assistant_text,
            verified: Vec::new(),
            dropped_unadmitted: 0,
            stripped_trailer: false,
        };
    };

    let display_text = if line_start == 0 {
        ""
    } else {
        assistant_text[..line_start].trim_end_matches([' ', '\t', '\r', '\n'])
    };

    let mut verified_buf = [CitedRule::new("", 0); MAX_ADMITTED_RULES_PER_TURN];
    let (kept_len, dropped_unadmitted) =
        filter_admitted_into(&parsed_buf[..parsed_len], admitted_rules, &mut verified_buf);
    let verified = if kept_len == 0 {
        Vec::new()
    } else {
        verified_buf[..kept_len].to_vec()
    };

    ExtractedRuleCitations {
        display_text,
        verified,
        dropped_unadmitted,
        stripped_trailer: true,
    }
}

#[cfg(test)]
mod tests {
    use super::{extract_rule_citations, CitedRule, RuleUseSource};
    use crate::{
        steers::{fold_steers, SteerEvent, SteerOriginKind, SteerSignalKind},
        timeline::{fold_session_timelines, fold_turn_timeline, TimelineWindow, TurnBounds},
        tools::{
            fingerprint_tool_target, fold_session_tools, hash_identifier_64, ToolCallObservation,
            ToolOutcomeClass,
        },
    };

    #[test]
    fn spec_atrace_004_trailing_rule_citations_stripped_and_validated() {
        for source in [
            RuleUseSource::Turn,
            RuleUseSource::AskOwner,
            RuleUseSource::Helper,
        ] {
            assert_eq!(RuleUseSource::parse(source.as_str()), Some(source));
        }

        let admitted = [
            CitedRule::new("money-order", 3),
            CitedRule::new("no-prose-comments", 1),
        ];
        let text = "Updated the ledger projection with `[inline]` links and [docs](https://nessa.dev).\r\n\r\n  [nessa-rules: money-order@3, no-prose-comments@1, money-order@3]  \r\n";
        let extracted = extract_rule_citations(text, &admitted);
        assert!(extracted.stripped_trailer);
        assert_eq!(
            extracted.display_text,
            "Updated the ledger projection with `[inline]` links and [docs](https://nessa.dev)."
        );
        assert_eq!(
            extracted.verified,
            vec![
                CitedRule::new("money-order", 3),
                CitedRule::new("no-prose-comments", 1),
            ]
        );
        assert_eq!(extracted.dropped_unadmitted, 0);

        let only_trailer = "[nessa-rules: money-order@3]\n";
        let stripped_only = {
            let owned_admitted = vec![CitedRule::new(String::from("money-order"), 3)];
            extract_rule_citations(only_trailer, &owned_admitted)
        };
        assert!(stripped_only.stripped_trailer);
        assert_eq!(stripped_only.display_text, "");
        assert_eq!(
            stripped_only.verified,
            vec![CitedRule::new("money-order", 3)]
        );
    }

    #[test]
    fn spec_atrace_004_unadmitted_or_stale_rule_revisions_dropped() {
        let admitted = [CitedRule::new("rule-a", 2)];

        let stale_and_unknown =
            "Applied the confirmed rule.\n\n[nessa-rules: rule-a@1, rule-a@2, ghost-rule@1, rule-a@3]";
        let extracted = extract_rule_citations(stale_and_unknown, &admitted);
        assert!(extracted.stripped_trailer);
        assert_eq!(extracted.display_text, "Applied the confirmed rule.");
        assert_eq!(extracted.verified, vec![CitedRule::new("rule-a", 2)]);
        assert_eq!(extracted.dropped_unadmitted, 3);

        let untouched_cases = [
            "No trailer here [markdown](https://example.com) and [1]",
            "Inline mention of [nessa-rules: rule-a@2] on a prose line",
            "Malformed empty:\n[nessa-rules: ]",
            "Malformed missing rev:\n[nessa-rules: rule-a]",
            "Malformed zero rev:\n[nessa-rules: rule-a@0]",
            "Malformed trailing comma:\n[nessa-rules: rule-a@2, ]",
            "Malformed nested brackets:\n[nessa-rules: [rule-a]@2]",
            "Code block closed after marker:\n```\n[nessa-rules: rule-a@2]\n```",
            "Unclosed trailer:\n[nessa-rules: rule-a@2",
        ];
        for sample in untouched_cases {
            let res = extract_rule_citations(sample, &admitted);
            assert!(!res.stripped_trailer, "unexpectedly stripped: {sample}");
            assert_eq!(res.display_text, sample);
            assert!(res.verified.is_empty());
            assert_eq!(res.dropped_unadmitted, 0);
        }
    }

    #[test]
    fn spec_atrace_005_chat_details_scorecard_and_origin_steers() {
        let turn = fold_turn_timeline(
            TurnBounds {
                submitted_ms: 1_000,
                started_ms: Some(1_100),
                settled_ms: 5_100,
            },
            &[
                TimelineWindow::user_permission(1_300, 2_300),
                TimelineWindow::tool_exec(2_300, 3_500),
            ],
        );
        let session_time = fold_session_timelines(&[turn]);
        assert_eq!(session_time.total_ms(), 4_100);
        assert_eq!(session_time.human_wait_ms(), 1_000);

        let calls = [
            ToolCallObservation {
                tool_key: hash_identifier_64("bash"),
                target_fingerprint: Some(fingerprint_tool_target("bash", Some("pnpm"))),
                exec_window_ms: Some((2_300, 3_500)),
                outcome: ToolOutcomeClass::Ok,
                edit: None,
            },
            ToolCallObservation {
                tool_key: hash_identifier_64("bash"),
                target_fingerprint: Some(fingerprint_tool_target("bash", Some("git"))),
                exec_window_ms: None,
                outcome: ToolOutcomeClass::DeniedByPerson,
                edit: None,
            },
        ];
        let tools = fold_session_tools(
            &[&calls],
            session_time.tool_exec_ms,
            session_time.active_ms(),
        );
        assert_eq!(tools.ok_calls, 1);
        assert_eq!(tools.executed_faults, 0);
        assert_eq!(tools.governance_blocks, 1);
        assert_eq!(tools.tool_active_share_bps, 3_000);

        let steers = fold_steers(&[
            SteerEvent {
                origin: SteerOriginKind::Person,
                signal: SteerSignalKind::PermissionDeny,
            },
            SteerEvent {
                origin: SteerOriginKind::Agent,
                signal: SteerSignalKind::MidTurnSteer { offset: 2 },
            },
            SteerEvent {
                origin: SteerOriginKind::Workflow,
                signal: SteerSignalKind::MidTurnSteer { offset: 5 },
            },
        ]);
        assert_eq!(steers.human_steers, 1);
        assert_eq!(steers.agent_steers, 1);
        assert_eq!(steers.workflow_steers, 1);

        let citations = extract_rule_citations(
            "Scorecard ready in ChatDetails.\n[nessa-rules: drawer-only@1]",
            &[CitedRule::new("drawer-only", 1)],
        );
        assert_eq!(citations.display_text, "Scorecard ready in ChatDetails.");
        assert_eq!(citations.verified, vec![CitedRule::new("drawer-only", 1)]);
    }
}
