//! Pure trailing `[nessa-rules: id@rev, ...]` citation extraction, validation, and rule-use records.

use crate::{
    project_rules::{MAX_RULES_IN_FORCE, MAX_RULE_ID_BYTES},
    ConversationId,
};

const TRAILER_PREFIX: &str = "[nessa-rules:";

/// Outcome state of a recorded project-rule use in `project_rule_uses`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleUseState {
    /// Confirmed rule was followed in a turn reply, ask assumption, or helper verdict.
    Followed,
    /// Rule-backed ask or helper verdict was overridden or sent back by a person.
    Corrected,
}

impl RuleUseState {
    /// Canonical storage string (`followed | corrected`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Followed => "followed",
            Self::Corrected => "corrected",
        }
    }

    /// Parse a stored rule-use state string.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "followed" => Some(Self::Followed),
            "corrected" => Some(Self::Corrected),
            _ => None,
        }
    }
}

/// Surface that recorded a row in `project_rule_uses`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleUseRecordSource {
    /// Assistant turn reply `[nessa-rules: id@rev, ...]` citation validated against admitted rules.
    Turn,
    /// `ask_owner` rule assumption or direct human override/return of a rule-backed ask.
    AskOwner,
    /// Decision helper `decision_screen` verdict citing confirmed rules via `citedRuleIds`.
    Helper,
    /// Post-settlement `"Change of plan"` (`followUpOf`) message overriding a rule-backed decision.
    Steer,
}

impl RuleUseRecordSource {
    /// Canonical storage string (`turn | ask_owner | helper | steer`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Turn => "turn",
            Self::AskOwner => "ask_owner",
            Self::Helper => "helper",
            Self::Steer => "steer",
        }
    }

    /// Parse a stored rule-use source string.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "turn" => Some(Self::Turn),
            "ask_owner" => Some(Self::AskOwner),
            "helper" => Some(Self::Helper),
            "steer" => Some(Self::Steer),
            _ => None,
        }
    }
}

/// Durable project-rule citation or correction row stored in `project_rule_uses`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredRuleUse {
    /// Conversation-namespaced deterministic key (`{conversation_id}:...`).
    pub use_id: String,
    /// Organization identifier owning the conversation.
    pub org_id: String,
    /// Project identifier associated with the conversation.
    pub project_id: String,
    /// Conversation identifier in which the use or correction occurred.
    pub conversation_id: String,
    /// 1-based turn index (`1` when recorded outside an indexed turn).
    pub turn_number: u64,
    /// Execution identifier or ask identifier for the use.
    pub turn_id: String,
    /// Optional ask or tool-call identifier associated with the use.
    pub tool_call_id: Option<String>,
    /// Cited rule identifier.
    pub rule_id: String,
    /// Cited monotonic rule revision (`>= 1`).
    pub rule_rev: u64,
    /// Recorded state (`followed` or `corrected`).
    pub state: RuleUseState,
    /// Recording surface (`turn`, `ask_owner`, `helper`, or `steer`).
    pub source: RuleUseRecordSource,
    /// Short bounded human-readable summary or override text.
    pub note: String,
    /// Unix timestamp in milliseconds when recorded.
    pub at_ms: u64,
}

impl StoredRuleUse {
    /// Format a conversation-namespaced `use_id` (`{conversation_id}:{kind}:{rest}`).
    #[must_use]
    pub fn namespaced_id(conversation_id: &ConversationId, kind: &str, rest: &str) -> String {
        format!("{conversation_id}:{kind}:{rest}")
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

/// Result of extracting and validating a trailing `[nessa-rules: id@rev, ...]` line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtractedRuleCitations<'a> {
    /// Visible assistant text with any syntactically valid trailing citation line stripped.
    pub display_text: &'a str,
    /// Deduplicated `(id, rev)` pairs admitted for the turn, in first-seen order.
    pub verified: Vec<CitedRule<&'a str>>,
    /// True when a syntactically valid trailing citation line outside code fences was stripped.
    pub stripped_trailer: bool,
}

fn parse_trailer_items<'a>(
    inner: &'a str,
    out: &mut [CitedRule<&'a str>; MAX_RULES_IN_FORCE],
) -> Option<usize> {
    if inner
        .bytes()
        .any(|b| matches!(b, b'[' | b']' | b'\r' | b'\n'))
    {
        return None;
    }
    let trimmed = inner.trim_matches([' ', '\t']);
    if trimmed.is_empty() {
        return None;
    }
    let mut len = 0usize;
    for part in trimmed.split(',') {
        let (id, rev_str) = part.trim_matches([' ', '\t']).split_once('@')?;
        let valid_id = !id.is_empty()
            && id.len() <= MAX_RULE_ID_BYTES
            && id
                .bytes()
                .all(|b| b.is_ascii_graphic() && !matches!(b, b'[' | b']' | b',' | b'@' | b'`'));
        if !valid_id || rev_str.is_empty() || !rev_str.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let rev = rev_str.parse::<u64>().ok().filter(|&r| r >= 1)?;
        if len < out.len() {
            out[len] = CitedRule::new(id, rev);
            len += 1;
        }
    }
    (len > 0).then_some(len)
}

fn inside_unclosed_fence(prefix: &str) -> bool {
    let mut open: Option<(u8, usize)> = None;
    for raw in prefix.split('\n') {
        let bytes = raw.strip_suffix('\r').unwrap_or(raw).as_bytes();
        let sp = bytes.iter().take(4).take_while(|&&b| b == b' ').count();
        let Some(&ch) = (sp < 4).then(|| bytes.get(sp)).flatten() else {
            continue;
        };
        let run = if ch == b'`' || ch == b'~' {
            bytes[sp..].iter().take_while(|&&b| b == ch).count()
        } else {
            0
        };
        if run < 3 {
            continue;
        }
        let after = &bytes[sp + run..];
        match open {
            None if !(ch == b'`' && after.contains(&b'`')) => open = Some((ch, run)),
            Some((och, need))
                if ch == och && run >= need && after.iter().all(|&b| b == b' ' || b == b'\t') =>
            {
                open = None
            }
            _ => {}
        }
    }
    open.is_some()
}

/// Strip a syntactically valid trailing `[nessa-rules: id@rev, ...]` line outside unclosed Markdown
/// code fences and validate cited `(id, rev)` pairs against `admitted_rules`.
#[must_use]
pub fn extract_rule_citations<'a, AdmittedId>(
    assistant_text: &'a str,
    admitted_rules: &[CitedRule<AdmittedId>],
) -> ExtractedRuleCitations<'a>
where
    &'a str: PartialEq<AdmittedId>,
{
    let keep = || ExtractedRuleCitations {
        display_text: assistant_text,
        verified: Vec::new(),
        stripped_trailer: false,
    };
    let trimmed = assistant_text.trim_end_matches([' ', '\t', '\r', '\n']);
    if !trimmed.ends_with(']') {
        return keep();
    }
    let start = trimmed.rfind('\n').map_or(0, |i| i + 1);
    let last = trimmed[start..].trim_start_matches([' ', '\t']);
    if !last.starts_with(TRAILER_PREFIX)
        || !last.ends_with(']')
        || inside_unclosed_fence(&trimmed[..start])
    {
        return keep();
    }
    let mut parsed = [CitedRule::new("", 0); MAX_RULES_IN_FORCE];
    let Some(n) = parse_trailer_items(&last[TRAILER_PREFIX.len()..last.len() - 1], &mut parsed)
    else {
        return keep();
    };
    let display_text = if start == 0 {
        ""
    } else {
        assistant_text[..start].trim_end_matches([' ', '\t', '\r', '\n'])
    };
    let mut verified = Vec::new();
    for c in &parsed[..n] {
        if admitted_rules
            .iter()
            .any(|r| c.id == r.id && c.rev == r.rev)
            && !verified.contains(c)
        {
            verified.push(*c);
        }
    }
    ExtractedRuleCitations {
        display_text,
        verified,
        stripped_trailer: true,
    }
}

#[cfg(test)]
mod tests {
    use super::{extract_rule_citations, CitedRule, RuleUseRecordSource, RuleUseState};

    #[test]
    fn trailing_citations_strip_deduplicate_validate_and_preserve_fences() {
        assert_eq!(
            RuleUseState::parse(RuleUseState::Followed.as_str()),
            Some(RuleUseState::Followed)
        );
        assert_eq!(
            RuleUseState::parse(RuleUseState::Corrected.as_str()),
            Some(RuleUseState::Corrected)
        );
        for s in [
            RuleUseRecordSource::Turn,
            RuleUseRecordSource::AskOwner,
            RuleUseRecordSource::Helper,
            RuleUseRecordSource::Steer,
        ] {
            assert_eq!(RuleUseRecordSource::parse(s.as_str()), Some(s));
        }
        let admitted = [
            CitedRule::new("money-order", 3),
            CitedRule::new("rule-a", 2),
        ];
        let txt = "Updated `[inline]` [docs](https://nessa.dev).\r\n\r\n  [nessa-rules: money-order@3, rule-a@1, ghost@1, money-order@3, rule-a@2] \n";
        let res = extract_rule_citations(txt, &admitted);
        assert!(
            res.stripped_trailer
                && res.display_text == "Updated `[inline]` [docs](https://nessa.dev)."
        );
        assert_eq!(
            res.verified,
            vec![
                CitedRule::new("money-order", 3),
                CitedRule::new("rule-a", 2)
            ]
        );
        let only = extract_rule_citations(
            "[nessa-rules: rule-a@2]\n",
            &[CitedRule::new(String::from("rule-a"), 2)],
        );
        assert!(only.stripped_trailer && only.display_text.is_empty());
        for untouched in [
            "No trailer [link](https://example.com) [1]",
            "Inline [nessa-rules: rule-a@2] mid-line",
            "Empty:\n[nessa-rules: ]",
            "Missing rev:\n[nessa-rules: rule-a]",
            "Zero rev:\n[nessa-rules: rule-a@0]",
            "Trailing comma:\n[nessa-rules: rule-a@2, ]",
            "Nested:\n[nessa-rules: [rule-a]@2]",
            "Closed fence:\n```\n[nessa-rules: rule-a@2]\n```",
            "Unclosed fence:\n```md\n[nessa-rules: rule-a@2]",
            "Unclosed tilde:\n~~~\n[nessa-rules: rule-a@2]",
            "Unclosed bracket:\n[nessa-rules: rule-a@2",
        ] {
            let r = extract_rule_citations(untouched, &admitted);
            assert!(!r.stripped_trailer && r.display_text == untouched && r.verified.is_empty());
        }
        let after = extract_rule_citations("```\ncode\n```\n[nessa-rules: rule-a@2]", &admitted);
        assert!(after.stripped_trailer && after.display_text == "```\ncode\n```");
    }
}
