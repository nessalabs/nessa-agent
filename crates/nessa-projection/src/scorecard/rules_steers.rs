use super::{
    ScorecardChanges, ScorecardMore, ScorecardPart, ScorecardRule, ScorecardRuleState,
    ScorecardRuleUse, ScorecardRulesSummary, ScorecardSpot, ScorecardStanding, ScorecardSteer,
    ScorecardSteerAsk, ScorecardSteerOrigin, ScorecardSteerPlace, ScorecardTestsStand,
    SessionToolFacts,
};
use nessa_agent_domain::agent_execution::{
    prompts::ProjectRuleContext,
    tools::{ToolContentView, ToolKind},
};
use nessa_agent_ports::agent_execution::{
    executions::ExecutionUpdate,
    sessions::{InvocationRecord, SessionSnapshot},
};
use nessa_conversation_core::{
    scorecard::{
        RuleUseState, SteerAskQuery, SteerKindFilter, SteerOriginFilter, SteerPageResult,
        SteerPlaceFilter, StoredRuleUse, StoredSteer,
    },
    ConversationId,
};
use nessa_trace_core::{rule_citations::MAX_ADMITTED_RULES_PER_TURN, steers::SteerOriginKind};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    path::{Component, Path},
};

const DAY_MS: u64 = 86_400_000;
const MAX_WATCHED_FILES_PER_TURN: usize = 32;

pub fn resolve_standing_and_tests(
    snapshot: Option<&SessionSnapshot>,
    tool_facts: &SessionToolFacts,
    live_turn_ids: &HashSet<String>,
    waiting_tool: Option<String>,
    waiting_question: Option<String>,
    has_changes: bool,
) -> (ScorecardStanding, Option<ScorecardTestsStand>) {
    let is_pushed = match (tool_facts.is_pushed, has_changes) {
        (Some(pushed), _) => Some(pushed),
        (None, true) => Some(false),
        (None, false) => None,
    };
    let last_cancelled = super::snapshot_last_cancelled(snapshot);
    let standing = if let Some(tool) = waiting_tool {
        ScorecardStanding::NeedsOk { tool }
    } else if let Some(question) = waiting_question {
        ScorecardStanding::NeedsAnswer { question }
    } else if !live_turn_ids.is_empty() && tool_facts.trailing_fail_streak >= 3 {
        ScorecardStanding::Stuck {
            failed_times: tool_facts.trailing_fail_streak,
        }
    } else if !live_turn_ids.is_empty() {
        ScorecardStanding::Working
    } else if last_cancelled {
        ScorecardStanding::Stopped
    } else {
        ScorecardStanding::Ready {
            is_pushed,
            still_failing: tool_facts.newest_still_failing_command.clone(),
        }
    };
    let tests = match &tool_facts.tests {
        Some(t) => Some(t.clone()),
        None if has_changes => Some(ScorecardTestsStand::NotRun),
        None => None,
    };
    (standing, tests)
}

pub fn summarize_rule_uses(uses: &[StoredRuleUse]) -> Option<ScorecardRulesSummary> {
    if uses.is_empty() {
        return None;
    }
    let corrected_ids: HashSet<&str> = uses
        .iter()
        .filter(|u| u.state == RuleUseState::Corrected)
        .map(|u| u.rule_id.as_str())
        .collect();
    Some(ScorecardRulesSummary {
        corrected: u32::try_from(corrected_ids.len()).unwrap_or(u32::MAX),
    })
}

pub fn fallback_changes(diff_totals: Option<(u64, u64)>) -> Option<ScorecardChanges> {
    diff_totals.map(|(additions, deletions)| ScorecardChanges {
        additions,
        deletions,
    })
}

pub fn snapshot_needs_confirmed_rules(
    snapshot: Option<&SessionSnapshot>,
    stored_uses: &[StoredRuleUse],
) -> bool {
    let mut told: HashSet<&str> = HashSet::new();
    for inv in snapshot.iter().flat_map(|s| &s.invocations) {
        for rule in inv.request.user_message.project_rules() {
            told.insert(rule.id());
        }
    }
    stored_uses
        .iter()
        .any(|u| !told.contains(u.rule_id.as_str()))
}

pub fn project_scorecard_rules(
    snapshot: Option<&SessionSnapshot>,
    stored_uses: &[StoredRuleUse],
    confirmed_fallback: &[ProjectRuleContext],
) -> Vec<ScorecardRule> {
    let mut order: Vec<String> = Vec::new();
    let mut told_by_id: HashMap<String, (u64, String)> = HashMap::new();
    for inv in snapshot.iter().flat_map(|s| &s.invocations) {
        for rule in inv.request.user_message.project_rules() {
            let id = rule.id().to_owned();
            match told_by_id.get_mut(&id) {
                None => {
                    order.push(id.clone());
                    told_by_id.insert(id, (rule.rev(), rule.text().to_owned()));
                }
                Some((rev, text)) => {
                    if rule.rev() >= *rev {
                        *rev = rule.rev();
                        *text = rule.text().to_owned();
                    }
                }
            }
        }
    }
    for rule in confirmed_fallback {
        let rid = rule.id().to_owned();
        if !told_by_id.contains_key(&rid) && stored_uses.iter().any(|u| u.rule_id == rid) {
            order.push(rid.clone());
            told_by_id.insert(rid, (rule.rev(), rule.text().to_owned()));
        }
    }

    let mut rules: Vec<ScorecardRule> = Vec::with_capacity(order.len());
    for rule_id in order {
        let Some((rev, text)) = told_by_id.remove(&rule_id) else {
            continue;
        };
        let mut has_corrected = false;
        let mut has_followed = false;
        let mut uses: Vec<ScorecardRuleUse> = Vec::new();
        for u in stored_uses.iter().filter(|u| u.rule_id == rule_id) {
            match u.state {
                RuleUseState::Corrected => has_corrected = true,
                RuleUseState::Followed => has_followed = true,
            }
            uses.push(ScorecardRuleUse {
                id: u.use_id.clone(),
                turn: u32::try_from(u.turn_number.max(1)).unwrap_or(u32::MAX),
                note: u.note.clone(),
                spot: ScorecardSpot {
                    turn_id: u.turn_id.clone(),
                    tool_call_id: u.tool_call_id.clone(),
                },
            });
        }
        let state = if has_corrected {
            ScorecardRuleState::Corrected
        } else if has_followed {
            ScorecardRuleState::Followed
        } else {
            ScorecardRuleState::Told
        };
        rules.push(ScorecardRule {
            id: rule_id,
            rev,
            text,
            state,
            uses,
        });
    }
    rules.sort_by_key(|r| r.state);
    rules.truncate(MAX_ADMITTED_RULES_PER_TURN);
    rules
}

pub fn build_steer_ask_query(
    scope: (String, String, String),
    session_id: &ConversationId,
    ask: &ScorecardSteerAsk,
    after_cursor: Option<String>,
    limit: u32,
    now_ms: u64,
) -> Option<SteerAskQuery> {
    let (org_id, owner_id, project_id) = scope;
    let origin = parse_origin_filter(ask.origin.as_deref())?;
    let (place, since_ms) = match ask.place {
        ScorecardSteerPlace::Chat => (
            SteerPlaceFilter::Chat {
                conversation_id: session_id.to_string(),
            },
            None,
        ),
        ScorecardSteerPlace::Project => (
            SteerPlaceFilter::Project { project_id },
            ask.days
                .map(|d| now_ms.saturating_sub(u64::from(d).saturating_mul(DAY_MS))),
        ),
        ScorecardSteerPlace::Everywhere => (
            SteerPlaceFilter::Everywhere,
            ask.days
                .map(|d| now_ms.saturating_sub(u64::from(d).saturating_mul(DAY_MS))),
        ),
    };
    Some(SteerAskQuery {
        org_id,
        owner_id,
        place,
        kind: match ask.kind {
            Some(k) => SteerKindFilter::Specific(k),
            None => SteerKindFilter::Any,
        },
        origin,
        since_ms,
        unsent_only: ask.is_unsent_only,
        after_cursor,
        limit: usize::try_from(limit).unwrap_or(200),
    })
}

pub fn project_steer_page(page: SteerPageResult) -> Option<ScorecardPart<ScorecardSteer>> {
    match page {
        SteerPageResult::Moved => None,
        SteerPageResult::Page { items, more } => Some(ScorecardPart {
            items: items.into_iter().map(map_stored_steer).collect(),
            more: more.map(|(left, cursor)| ScorecardMore {
                left: u32::try_from(left).unwrap_or(u32::MAX),
                cursor,
            }),
        }),
    }
}

fn parse_origin_filter(raw: Option<&str>) -> Option<SteerOriginFilter> {
    match raw {
        None | Some("any") => Some(SteerOriginFilter::Any),
        Some("human") => Some(SteerOriginFilter::HumanOnly),
        Some(other) => SteerOriginKind::parse(other)
            .map(|kind| SteerOriginFilter::Specific(kind.as_str().to_owned())),
    }
}

fn map_stored_steer(s: StoredSteer) -> ScorecardSteer {
    let kind = SteerOriginKind::parse(&s.origin_kind).unwrap_or(SteerOriginKind::Internal);
    ScorecardSteer {
        id: s.steer_id,
        kind: s.kind,
        origin: ScorecardSteerOrigin {
            kind,
            detail: s.origin_detail,
        },
        words: s.words,
        at_ms: s.at_ms,
        sent_at_ms: s.sent_at_ms,
        chat_title: s.chat_title,
        before: s.before_text,
        target: s.target_text,
        after: s.after_text,
    }
}

pub fn select_accessible_steers<'a>(
    loaded: &'a [StoredSteer],
    steer_ids: &[String],
    session_str: &str,
    catalogue_owner_id: &str,
    project_id: &str,
    is_named_channel: bool,
) -> Vec<&'a StoredSteer> {
    let accessible: HashMap<&str, &StoredSteer> = loaded
        .iter()
        .filter(|steer| {
            steer.conversation_id == session_str
                || steer.owner_id == catalogue_owner_id
                || (is_named_channel && steer.project_id == project_id)
        })
        .map(|s| (s.steer_id.as_str(), s))
        .collect();
    let mut ordered = Vec::with_capacity(accessible.len());
    let mut seen = HashSet::new();
    for id in steer_ids {
        if seen.insert(id.as_str()) {
            if let Some(found) = accessible.get(id.as_str()) {
                ordered.push(*found);
            }
        }
    }
    ordered
}

pub fn derive_steer_conversation_id(
    org_id: &str,
    owner_id: &str,
    request_id: &str,
) -> Option<ConversationId> {
    let mut hasher = Sha256::new();
    hasher.update(b"nessa.scorecard.sendSteers\0");
    hasher.update(org_id.as_bytes());
    hasher.update(b"\0");
    hasher.update(owner_id.as_bytes());
    hasher.update(b"\0");
    hasher.update(request_id.as_bytes());
    let digest = hasher.finalize();
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let uuid = uuid::Uuid::from_bytes(bytes);
    ConversationId::new(&uuid.to_string()).ok()
}

pub fn derive_steer_execution_id(request_id: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"nessa.scorecard.sendSteers.turn\0");
    hasher.update(request_id.as_bytes());
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(43);
    hex.push_str("steer-turn-");
    for byte in &digest[..16] {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{byte:02x}");
    }
    hex
}

pub fn build_steer_send_prompt(prompt: &str, steers: &[&StoredSteer]) -> String {
    let items: Vec<serde_json::Value> = steers
        .iter()
        .map(|s| {
            serde_json::json!({
                "id": s.steer_id,
                "kind": s.kind.as_str(),
                "origin": {
                    "kind": s.origin_kind,
                    "detail": s.origin_detail,
                },
                "sessionTitle": s.chat_title,
                "atMs": s.at_ms,
                "before": s.before_text,
                "target": s.target_text,
                "words": s.words,
                "after": s.after_text,
            })
        })
        .collect();
    let encoded = serde_json::to_string_pretty(&items).unwrap_or_else(|_| "[]".to_owned());
    format!("{}\n\n<steers>\n{encoded}\n</steers>", prompt.trim())
}

pub fn edited_relative_paths(folder: &Path, record: &InvocationRecord) -> Vec<String> {
    let mut seen = Vec::new();
    let mut add = |raw: &str| {
        if seen.len() >= MAX_WATCHED_FILES_PER_TURN {
            return;
        }
        let Some(rel) = relative_within(folder, raw) else {
            return;
        };
        if !seen.contains(&rel) {
            seen.push(rel);
        }
    };
    for event in &record.events {
        let ExecutionUpdate::Tool(update) = event.update() else {
            continue;
        };
        let is_edit = matches!(
            update.kind(),
            Some(ToolKind::Edit | ToolKind::Delete | ToolKind::Move)
        );
        if let Some(content) = update.content().as_ref() {
            for item in content {
                if let ToolContentView::Diff { path, .. } = item.view() {
                    add(path.as_str());
                }
            }
        }
        if is_edit {
            if let Some(locations) = update.locations().as_ref() {
                for loc in locations {
                    add(loc.path().as_str());
                }
            }
        }
    }
    seen
}

fn relative_within(folder: &Path, raw: &str) -> Option<String> {
    let trimmed = raw.trim().strip_prefix("file://").unwrap_or(raw.trim());
    if trimmed.is_empty() {
        return None;
    }
    let path = Path::new(trimmed);
    let rel = if path.is_absolute() {
        path.strip_prefix(folder).ok()?
    } else {
        path
    };
    let mut parts = Vec::new();
    for component in rel.components() {
        match component {
            Component::Normal(seg) => parts.push(seg.to_str()?),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}
