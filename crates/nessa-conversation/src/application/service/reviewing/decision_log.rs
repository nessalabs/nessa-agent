use std::collections::{BTreeMap, HashMap};

use nessa_agent_domain::agent_execution::executions::Initiator;
use nessa_auth_ports::domain::{OrganizationId, OwnerRef, PrincipalId};
use nessa_conversation_core::decision_explain::{cut_utf8_prefix, day_bucket_start, DAY_MS};
use nessa_conversation_core::decision_helper::MAX_DECISION_CHANGE_BYTES;
use nessa_conversation_core::project_rules::{RuleState, ALL_PROJECTS, MAX_OVERVIEW_GUESSES};
use nessa_conversation_core::ConversationId;
use nessa_session_view::view::{
    is_interaction_key, AssumptionBasis, DecisionActor, OwnerAsk, OwnerDecisionOutcome,
    MAX_DECISION_ANSWER_BYTES,
};

use super::super::sending::settled_turns::{ended_unread, invocation, SettledHistory};
use super::super::{
    load_conversation, ChannelError, ConversationCaller, ConversationError, ConversationService,
};
use super::project_rules::{decorate_proposals, DecisionExplainedEvent, ProjectRuleProposalView};
use crate::application::access_policy::{ExplainAdmission, ExplainFact, EXPLAIN_WINDOW_MS};
use crate::application::{
    DecisionChangeRecord, HelperSettingsFlags, StoredDecisionLogRow, StoredHelperNote,
    StoredHelperSettings,
};
use crate::domain::{ChannelId, Conversation};

pub const OVERVIEW_DAYS: usize = 14;
pub const MAX_OVERVIEW_PROJECTS: usize = 256;
pub const MAX_OVERVIEW_RECENT: usize = 20;
const DEFAULT_LOG_LIMIT: usize = 50;
const NO_PROJECT: &str = "No project";
pub const MAX_LOG_LIMIT: usize = 100;
pub const MAX_DECISION_TAUGHT_BYTES: usize = 1088;
pub(crate) const MAX_DECISION_PROJECT_ID_CHARS: usize = 128;
pub(crate) const MAX_DECISION_CURSOR_CHARS: usize = 128;

pub(in crate::application::service) struct FollowUp {
    pub(in crate::application::service) conversation: ConversationId,
    pub(in crate::application::service) ask_id: String,
    pub(in crate::application::service) caller: ConversationCaller,
    pub(in crate::application::service) execution: String,
    pub(in crate::application::service) text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecisionExplainOutcome {
    pub ask_id: String,
    pub reason: String,
    pub explained_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecisionLogEntry {
    pub row: StoredDecisionLogRow,
    pub against_recommendation: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecisionLogPageResult {
    pub rows: Vec<DecisionLogEntry>,
    pub next_cursor: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DecisionOverviewTotals {
    pub decided: u64,
    pub by_you: u64,
    pub by_helper: u64,
    pub against: u64,
    pub sent_back: u64,
    pub guessed: u64,
    pub predicted: u64,
    pub rules: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecisionDayBucket {
    pub day_ms: u64,
    pub by_you: u64,
    pub by_helper: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecisionProjectSummary {
    pub project_id: String,
    pub name: String,
    pub totals: DecisionOverviewTotals,
    pub vision: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecisionRecentActor {
    You,
    Helper,
    SentBack,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecisionRecentRow {
    pub ask_id: String,
    pub conversation_id: Option<ConversationId>,
    pub question: String,
    pub answer: String,
    pub by: DecisionRecentActor,
    pub against: bool,
    pub taught: Option<String>,
    pub can_show_anyway: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecisionAgentGuess {
    pub text: String,
    pub count: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecisionRuleQuestionView {
    pub conversation_id: ConversationId,
    pub ask_id: String,
    pub question: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecisionOverview {
    pub project_id: Option<String>,
    pub days: Vec<DecisionDayBucket>,
    pub totals: DecisionOverviewTotals,
    pub projects: Vec<DecisionProjectSummary>,
    pub recent: Vec<DecisionRecentRow>,
    pub proposals: Vec<ProjectRuleProposalView>,
    pub guesses: Vec<DecisionAgentGuess>,
    pub next_question: Option<DecisionRuleQuestionView>,
    pub helper: StoredHelperSettings,
    pub notes: Vec<StoredHelperNote>,
    pub notes_truncated: bool,
    pub truncated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectOverviewMeta {
    pub project_id: String,
    pub name: String,
    pub vision: bool,
}

pub fn cut_decision_reason(raw: &str) -> Option<String> {
    cut_utf8_prefix(raw, MAX_DECISION_ANSWER_BYTES).map(ToOwned::to_owned)
}

fn validate_project_id(project_id: Option<&str>) -> Result<(), ConversationError> {
    if let Some(id) = project_id {
        if id.is_empty() || id.chars().count() > MAX_DECISION_PROJECT_ID_CHARS {
            return Err(ConversationError::InvalidInput);
        }
    }
    Ok(())
}

pub fn is_against_recommendation(ask: &OwnerAsk, outcome: Option<&OwnerDecisionOutcome>) -> bool {
    match outcome {
        Some(OwnerDecisionOutcome::Decided { choice, .. }) => *choice != Some(ask.recommended),
        _ => false,
    }
}

fn is_person_actor(actor: DecisionActor) -> bool {
    matches!(
        actor,
        DecisionActor::Chat | DecisionActor::Pill | DecisionActor::Voice
    )
}

fn overview_window_bounds(now_ms: u64) -> (u64, u64) {
    let today_start = day_bucket_start(now_ms, DAY_MS);
    let window_start = today_start.saturating_sub(((OVERVIEW_DAYS - 1) as u64) * DAY_MS);
    (window_start, today_start)
}

fn in_overview_window(at_ms: u64, window_start: u64, today_start: u64) -> bool {
    let bucket_ms = day_bucket_start(at_ms, DAY_MS);
    bucket_ms >= window_start && bucket_ms <= today_start
}

fn fold_totals(
    rows: &[&StoredDecisionLogRow],
    window_start: u64,
    today_start: u64,
) -> DecisionOverviewTotals {
    let mut totals = DecisionOverviewTotals::default();
    let mut agreement_rows: Vec<(Option<u8>, Option<u8>, bool)> = Vec::new();
    for row in rows {
        match &row.outcome {
            Some(OwnerDecisionOutcome::Decided {
                at_ms,
                settled_by,
                choice,
                ..
            }) if in_overview_window(*at_ms, window_start, today_start) => {
                totals.decided += 1;
                let by_person = is_person_actor(*settled_by);
                if by_person {
                    totals.by_you += 1;
                } else {
                    totals.by_helper += 1;
                }
                if *choice != Some(row.ask.recommended) {
                    totals.against += 1;
                }
                agreement_rows.push((row.prediction_choice, *choice, by_person));
            }
            Some(OwnerDecisionOutcome::Returned { at_ms, .. })
                if in_overview_window(*at_ms, window_start, today_start) =>
            {
                totals.sent_back += 1;
            }
            Some(
                OwnerDecisionOutcome::Decided { .. }
                | OwnerDecisionOutcome::Returned { .. }
                | OwnerDecisionOutcome::Replaced { .. }
                | OwnerDecisionOutcome::Withdrawn { .. },
            )
            | None => {}
        }
    }
    let agreement = nessa_conversation_core::decision_helper::fold_agreement(&agreement_rows);
    totals.guessed = agreement.guessed;
    totals.predicted = agreement.predicted;
    totals
}

fn fold_days(
    rows: &[&StoredDecisionLogRow],
    window_start: u64,
    today_start: u64,
) -> Vec<DecisionDayBucket> {
    let mut buckets = Vec::with_capacity(OVERVIEW_DAYS);
    for offset in (0..OVERVIEW_DAYS).rev() {
        let day_ms = today_start.saturating_sub((offset as u64) * DAY_MS);
        buckets.push(DecisionDayBucket {
            day_ms,
            by_you: 0,
            by_helper: 0,
        });
    }
    for row in rows {
        let Some(OwnerDecisionOutcome::Decided {
            at_ms, settled_by, ..
        }) = &row.outcome
        else {
            continue;
        };
        if !in_overview_window(*at_ms, window_start, today_start) {
            continue;
        }
        let bucket_ms = day_bucket_start(*at_ms, DAY_MS);
        if let Some(bucket) = buckets.iter_mut().find(|bucket| bucket.day_ms == bucket_ms) {
            if is_person_actor(*settled_by) {
                bucket.by_you += 1;
            } else {
                bucket.by_helper += 1;
            }
        }
    }
    buckets
}

enum RecentOutcome<'a> {
    Decided {
        text: &'a str,
        choice: Option<u8>,
        settled_by: DecisionActor,
    },
    Returned {
        reason: &'a str,
    },
}

struct RecentCandidate<'a> {
    at_ms: u64,
    row: &'a StoredDecisionLogRow,
    outcome: RecentOutcome<'a>,
}

fn recent_candidate(row: &StoredDecisionLogRow) -> Option<RecentCandidate<'_>> {
    let (at_ms, outcome) = match row.outcome.as_ref()? {
        OwnerDecisionOutcome::Decided {
            text,
            choice,
            at_ms,
            settled_by,
        } => (
            *at_ms,
            RecentOutcome::Decided {
                text: text.as_str(),
                choice: *choice,
                settled_by: *settled_by,
            },
        ),
        OwnerDecisionOutcome::Returned { reason, at_ms, .. } => (
            *at_ms,
            RecentOutcome::Returned {
                reason: reason.as_str(),
            },
        ),
        OwnerDecisionOutcome::Replaced { .. } | OwnerDecisionOutcome::Withdrawn { .. } => {
            return None;
        }
    };
    Some(RecentCandidate {
        at_ms,
        row,
        outcome,
    })
}

fn recent_row(candidate: RecentCandidate<'_>) -> DecisionRecentRow {
    let row = candidate.row;
    let (answer, by) = match candidate.outcome {
        RecentOutcome::Decided {
            text,
            choice,
            settled_by,
        } => {
            let label = choice
                .and_then(|idx| row.ask.choices.get(usize::from(idx)))
                .map(|c| c.label.clone())
                .unwrap_or_else(|| text.to_owned());
            let label = if label.trim().is_empty() {
                "Answered".to_owned()
            } else {
                label
            };
            let actor = if is_person_actor(settled_by) {
                DecisionRecentActor::You
            } else {
                DecisionRecentActor::Helper
            };
            (label, actor)
        }
        RecentOutcome::Returned { reason } => {
            let text = if reason.trim().is_empty() {
                "Sent back".to_owned()
            } else {
                reason.to_owned()
            };
            (text, DecisionRecentActor::SentBack)
        }
    };
    let taught = row
        .reason
        .as_deref()
        .filter(|reason| !reason.is_empty())
        .map(|reason| format!("Said \u{201C}{reason}\u{201D}"));
    DecisionRecentRow {
        ask_id: row.ask.ask_id.clone(),
        conversation_id: Some(row.conversation_id.clone()),
        question: row.ask.question.clone(),
        answer,
        by,
        against: is_against_recommendation(&row.ask, row.outcome.as_ref()),
        taught,
        can_show_anyway: row.can_show_anyway(),
    }
}

pub fn fold_overview(
    rows: &[StoredDecisionLogRow],
    known_projects: &[ProjectOverviewMeta],
    project_filter: Option<&str>,
    now_ms: u64,
) -> DecisionOverview {
    let mut meta_by_id: BTreeMap<String, (String, bool)> = BTreeMap::new();
    for project in known_projects {
        meta_by_id.insert(
            project.project_id.clone(),
            (project.name.clone(), project.vision),
        );
    }
    let mut grouped: BTreeMap<&str, Vec<&StoredDecisionLogRow>> = BTreeMap::new();
    for project in known_projects {
        grouped.entry(project.project_id.as_str()).or_default();
    }
    for row in rows {
        grouped
            .entry(row.project_id.as_str())
            .or_default()
            .push(row);
        meta_by_id.entry(row.project_id.clone()).or_insert_with(|| {
            let name = if row.project_id == ChannelId::DEFAULT {
                NO_PROJECT.to_owned()
            } else {
                row.project_id.clone()
            };
            (name, false)
        });
    }
    let (window_start, today_start) = overview_window_bounds(now_ms);
    let mut projects: Vec<DecisionProjectSummary> = grouped
        .into_iter()
        .map(|(project_id, project_rows)| {
            let (name, vision) = meta_by_id
                .get(project_id)
                .cloned()
                .unwrap_or_else(|| (project_id.to_owned(), false));
            DecisionProjectSummary {
                project_id: project_id.to_owned(),
                name,
                totals: fold_totals(&project_rows, window_start, today_start),
                vision,
            }
        })
        .collect();
    projects.sort_by(|left, right| {
        right
            .totals
            .decided
            .cmp(&left.totals.decided)
            .then_with(|| left.name.cmp(&right.name))
            .then_with(|| left.project_id.cmp(&right.project_id))
    });

    let active_filter = project_filter;
    let projects_truncated = projects.len() > MAX_OVERVIEW_PROJECTS;
    if projects_truncated {
        if let Some(target) = active_filter {
            if let Some(pos) = projects
                .iter()
                .position(|project| project.project_id == target)
            {
                if pos >= MAX_OVERVIEW_PROJECTS {
                    projects.swap(MAX_OVERVIEW_PROJECTS - 1, pos);
                }
            }
        }
        projects.truncate(MAX_OVERVIEW_PROJECTS);
    }
    let scoped: Vec<&StoredDecisionLogRow> = rows
        .iter()
        .filter(|row| active_filter.is_none_or(|target| row.project_id == target))
        .collect();
    let totals = fold_totals(&scoped, window_start, today_start);
    let days = fold_days(&scoped, window_start, today_start);
    let mut recent_candidates: Vec<RecentCandidate<'_>> = scoped
        .iter()
        .copied()
        .filter_map(recent_candidate)
        .collect();
    recent_candidates.sort_by(|left, right| {
        right
            .at_ms
            .cmp(&left.at_ms)
            .then_with(|| right.row.rowid.cmp(&left.row.rowid))
    });
    let recent_truncated = recent_candidates.len() > MAX_OVERVIEW_RECENT;
    let recent: Vec<DecisionRecentRow> = recent_candidates
        .into_iter()
        .take(MAX_OVERVIEW_RECENT)
        .map(recent_row)
        .collect();
    let (guesses, guesses_truncated) = fold_guesses(&scoped);

    DecisionOverview {
        project_id: active_filter.map(ToOwned::to_owned),
        days,
        totals,
        projects,
        recent,
        proposals: Vec::new(),
        guesses,
        next_question: None,
        helper: StoredHelperSettings {
            defaults: HelperSettingsFlags::default(),
            own: None,
            rev: 1,
        },
        notes: Vec::new(),
        notes_truncated: false,
        truncated: projects_truncated || recent_truncated || guesses_truncated,
    }
}

fn fold_guesses(rows: &[&StoredDecisionLogRow]) -> (Vec<DecisionAgentGuess>, bool) {
    let mut counts: HashMap<String, (String, u64)> = HashMap::new();
    for row in rows {
        if !matches!(row.outcome, Some(OwnerDecisionOutcome::Decided { .. })) {
            continue;
        }
        for assumption in &row.ask.assumptions {
            if !matches!(assumption.basis, AssumptionBasis::Guess) {
                continue;
            }
            let text = assumption.text.trim();
            if text.is_empty() {
                continue;
            }
            let key = text.to_lowercase();
            counts
                .entry(key)
                .and_modify(|(_, count)| *count += 1)
                .or_insert_with(|| (text.to_owned(), 1));
        }
    }
    let mut guesses: Vec<DecisionAgentGuess> = counts
        .into_values()
        .map(|(text, count)| DecisionAgentGuess { text, count })
        .collect();
    guesses.sort_by(|left, right| {
        right
            .count
            .cmp(&left.count)
            .then_with(|| left.text.cmp(&right.text))
    });
    let truncated = guesses.len() > MAX_OVERVIEW_GUESSES;
    guesses.truncate(MAX_OVERVIEW_GUESSES);
    (guesses, truncated)
}

impl ConversationService {
    pub(in crate::application::service) async fn admit_decision_rows(
        &self,
        caller: &ConversationCaller,
        rows: Vec<StoredDecisionLogRow>,
    ) -> Result<Vec<StoredDecisionLogRow>, ConversationError> {
        let mut records: HashMap<ConversationId, Option<Conversation>> = HashMap::new();
        let mut admitted = Vec::with_capacity(rows.len());
        for row in rows {
            if !records.contains_key(&row.conversation_id) {
                let record =
                    load_conversation(self.inner.metadata.as_ref(), &row.conversation_id).await?;
                records.insert(row.conversation_id.clone(), record);
            }
            let Some(Some(record)) = records.get(&row.conversation_id) else {
                continue;
            };
            if self
                .access()
                .may_read_decision(record, row.asked_of.as_deref(), caller)?
            {
                admitted.push(row);
            }
        }
        Ok(admitted)
    }

    pub async fn explain_decision(
        &self,
        caller: ConversationCaller,
        conversation_id: Option<ConversationId>,
        ask_id: String,
        reason: String,
    ) -> Result<DecisionExplainOutcome, ConversationError> {
        let _admission = self.admit().await?;
        caller.actor()?;
        if !is_interaction_key(&ask_id) {
            return Err(ConversationError::InvalidInput);
        }
        let Some(kept) = cut_decision_reason(&reason) else {
            return Err(ConversationError::InvalidInput);
        };
        let Some(initial) = self
            .inner
            .summaries
            .decision_by_ask(conversation_id.as_ref(), &ask_id)
            .await?
        else {
            return Err(ConversationError::NotFound);
        };
        let _writes = self
            .inner
            .records
            .summary_writes()
            .lock(&initial.conversation_id)
            .await;
        let Some(row) = self
            .inner
            .summaries
            .decision_by_ask(Some(&initial.conversation_id), &ask_id)
            .await?
        else {
            return Err(ConversationError::NotFound);
        };
        let Some(record) =
            load_conversation(self.inner.metadata.as_ref(), &row.conversation_id).await?
        else {
            return Err(ConversationError::NotFound);
        };
        let now_ms = self.inner.clock.unix_milliseconds();
        match self.access().admit_explain(
            &record,
            row.asked_of.as_deref(),
            &caller,
            ExplainFact {
                settled: row.outcome.is_some(),
                settler: row.settled_by_principal.as_deref(),
                settled_at_ms: row.settled_at_ms,
                now_ms,
                window_ms: EXPLAIN_WINDOW_MS,
            },
        )? {
            ExplainAdmission::Allowed => {}
            ExplainAdmission::AskNotSettled => return Err(ConversationError::AskNotSettled),
            ExplainAdmission::WindowExpired => return Err(ConversationError::ExplainWindowExpired),
            ExplainAdmission::Refused => return Err(ConversationError::NotFound),
        }
        let updated = self
            .inner
            .summaries
            .explain_decision(&row.conversation_id, &ask_id, &kept, now_ms)
            .await?;
        if !updated {
            return Err(ConversationError::AskNotSettled);
        }
        self.inner.live_changes.publish(&row.conversation_id);
        self.notify_decision_explained(DecisionExplainedEvent {
            organization_id: caller.organization_id.clone(),
            project_id: row.project_id.clone(),
            conversation_id: row.conversation_id.clone(),
            ask_id: ask_id.clone(),
            asked_of: row.asked_of.clone(),
            reason: kept.clone(),
            explained_at_ms: now_ms,
        });
        Ok(DecisionExplainOutcome {
            ask_id,
            reason: kept,
            explained_at_ms: now_ms,
        })
    }

    pub(in crate::application::service) async fn admit_follow_up(
        &self,
        conversation: &ConversationId,
        caller: &ConversationCaller,
        initiator: &Initiator,
        ask_id: &str,
        execution: &str,
    ) -> Result<(), ConversationError> {
        let row = self
            .inner
            .summaries
            .decision_by_ask(Some(conversation), ask_id)
            .await?
            .ok_or(ConversationError::AskNotSettled)?;
        let record = load_conversation(self.inner.metadata.as_ref(), conversation)
            .await?
            .ok_or(ConversationError::NotFound)?;
        if !self
            .access()
            .may_follow_up(&record, row.asked_of.as_deref(), caller, initiator)?
            || !matches!(row.outcome, Some(OwnerDecisionOutcome::Decided { .. }))
        {
            return Err(ConversationError::AskNotSettled);
        }
        self.inner
            .summaries
            .record_follow_up(conversation, execution, ask_id)
            .await
    }

    async fn change_history(&self, conversation: &ConversationId) -> SettledHistory {
        self.history_with(self.live(conversation).await, conversation)
            .await
            .unwrap_or_default()
    }

    pub(in crate::application::service) async fn drop_unread_changes(
        &self,
        conversation: &ConversationId,
    ) {
        let changed = match self.inner.summaries.changed_decisions(conversation).await {
            Ok(changed) if changed.is_empty() => return,
            Ok(changed) => changed,
            Err(error) => {
                tracing::warn!(%conversation, ?error, "the changes to a chat's decisions could not be read");
                return;
            }
        };
        let history = self.change_history(conversation).await;
        for execution in changed.keys() {
            if ended_unread(&history, execution) {
                self.withdraw_follow_up(conversation, execution).await;
            }
        }
    }

    pub(in crate::application::service) async fn keep_follow_up(&self, follow_up: FollowUp) {
        let FollowUp {
            conversation,
            ask_id,
            caller,
            execution,
            text,
        } = follow_up;
        let history = self.change_history(&conversation).await;
        if ended_unread(&history, &execution) {
            return;
        }
        let sent_at_ms = invocation(&history, &execution)
            .and_then(|record| record.scheduling.first())
            .and_then(|sent| sent.at_ms);
        let Some(text) = cut_utf8_prefix(&text, MAX_DECISION_CHANGE_BYTES) else {
            return;
        };
        let change = DecisionChangeRecord {
            text: text.to_owned(),
            at_ms: sent_at_ms.unwrap_or_else(|| self.inner.clock.unix_milliseconds()),
            by: caller.answerer().as_str().to_owned(),
            execution,
        };
        match self
            .inner
            .summaries
            .record_decision_change(&conversation, &ask_id, change)
            .await
        {
            Ok(false) => {}
            Ok(true) => {
                self.inner.live_changes.publish(&conversation);
                self.announce_decision_change(&conversation, &ask_id).await;
            }
            Err(error) => {
                tracing::warn!(%conversation, ask = %ask_id, ?error, "a change was sent to the agent but not kept on its decision");
            }
        }
        self.drop_unread_changes(&conversation).await;
    }

    async fn withdraw_follow_up(&self, conversation: &ConversationId, execution: &str) {
        match self
            .inner
            .summaries
            .withdraw_decision_change(conversation, execution)
            .await
        {
            Ok(None) => {}
            Ok(Some(ask_id)) => {
                self.inner.live_changes.publish(conversation);
                self.announce_decision_change(conversation, &ask_id).await;
            }
            Err(error) => {
                tracing::warn!(%conversation, execution, ?error, "a change was removed before the agent read it but is still kept on its decision");
            }
        }
    }

    async fn announce_decision_change(&self, conversation: &ConversationId, ask_id: &str) {
        match self
            .inner
            .summaries
            .decision_by_ask(Some(conversation), ask_id)
            .await
        {
            Ok(Some(row)) => {
                if let Ok(organization) = OrganizationId::new(&row.organization_id) {
                    self.broadcast_rule_change(
                        &organization,
                        &row.project_id,
                        row.asked_of
                            .as_deref()
                            .and_then(|id| PrincipalId::new(id).ok()),
                        None,
                        0,
                    )
                    .await;
                }
            }
            Ok(None) => {}
            Err(error) => {
                tracing::warn!(%conversation, ask = ask_id, ?error, "open decision lists were not told about a change");
            }
        }
    }

    pub async fn decision_log(
        &self,
        caller: ConversationCaller,
        project_id: Option<String>,
        cursor: Option<String>,
        limit: Option<usize>,
    ) -> Result<DecisionLogPageResult, ConversationError> {
        let _admission = self.admit().await?;
        caller.actor()?;
        validate_project_id(project_id.as_deref())?;
        let cursor_rowid = match cursor {
            Some(raw) => {
                if raw.is_empty()
                    || raw.starts_with('0')
                    || raw.chars().count() > MAX_DECISION_CURSOR_CHARS
                    || !raw.bytes().all(|byte| byte.is_ascii_digit())
                {
                    return Err(ConversationError::InvalidInput);
                }
                let parsed = raw
                    .parse::<i64>()
                    .map_err(|_| ConversationError::InvalidInput)?;
                if parsed <= 0 {
                    return Err(ConversationError::InvalidInput);
                }
                Some(parsed)
            }
            None => None,
        };
        let limit = match limit {
            Some(0) => return Err(ConversationError::InvalidInput),
            Some(value) if value > MAX_LOG_LIMIT => return Err(ConversationError::InvalidInput),
            Some(value) => value,
            None => DEFAULT_LOG_LIMIT,
        };
        let page = self
            .inner
            .summaries
            .decision_log_page(
                &caller.organization_id,
                caller.answerer(),
                project_id.as_deref(),
                cursor_rowid,
                limit,
            )
            .await?;
        let admitted = self.admit_decision_rows(&caller, page.rows).await?;
        let rows = admitted
            .into_iter()
            .map(|row| {
                let against_recommendation =
                    is_against_recommendation(&row.ask, row.outcome.as_ref());
                DecisionLogEntry {
                    row,
                    against_recommendation,
                }
            })
            .collect();
        Ok(DecisionLogPageResult {
            rows,
            next_cursor: page.next_cursor_rowid.map(|rowid| rowid.to_string()),
        })
    }

    pub async fn decision_overview(
        &self,
        caller: ConversationCaller,
        project_id: Option<String>,
    ) -> Result<DecisionOverview, ConversationError> {
        let admission = self.admit().await?;
        caller.actor()?;
        validate_project_id(project_id.as_deref())?;
        let raw_rows = self
            .inner
            .summaries
            .decision_log_all(&caller.organization_id, caller.answerer(), None)
            .await?;
        let rows = self.admit_decision_rows(&caller, raw_rows).await?;
        let mut known_projects = Vec::new();
        let mut project_people =
            HashMap::from([(ChannelId::DEFAULT.to_owned(), caller.answerer().clone())]);
        match self.list_channels_admitted(&caller, &admission).await {
            Ok(listing) => {
                for channel in listing.channels {
                    if let OwnerRef::Person(person) = channel.owner().subject() {
                        project_people.insert(channel.id().as_str().to_owned(), person.clone());
                    }
                    known_projects.push(ProjectOverviewMeta {
                        project_id: channel.id().as_str().to_owned(),
                        name: channel.name().as_str().to_owned(),
                        vision: false,
                    });
                }
            }
            Err(error @ ChannelError::Forbidden) => {
                tracing::warn!(?error, "channel listing unavailable for decision overview");
            }
            Err(ChannelError::Storage) => return Err(ConversationError::Metadata),
            Err(ChannelError::OwnerRequired) => return Err(ConversationError::OwnerRequired),
            Err(
                ChannelError::Unavailable
                | ChannelError::InvalidInput
                | ChannelError::NotConfigured
                | ChannelError::Folder(_)
                | ChannelError::ResourceNotFound
                | ChannelError::LimitReached
                | ChannelError::RequestConflict
                | ChannelError::PlaceChanged
                | ChannelError::BoxNotFound
                | ChannelError::Copy(_)
                | ChannelError::HoldsIssues
                | ChannelError::ProfileNotUsable,
            ) => return Err(ConversationError::Unavailable),
        }
        let now_ms = self.inner.clock.unix_milliseconds();
        let mut overview = fold_overview(&rows, &known_projects, project_id.as_deref(), now_ms);

        let visible_projects: std::collections::HashSet<String> = known_projects
            .iter()
            .map(|project| project.project_id.clone())
            .chain(std::iter::once(ChannelId::DEFAULT.to_owned()))
            .collect();

        let all_rules = self
            .inner
            .summaries
            .list_org_project_rules(&caller.organization_id, caller.answerer().as_str())
            .await?;
        let mut confirmed_by_project: HashMap<String, u64> = HashMap::new();
        for rule in &all_rules {
            if rule.state == RuleState::Confirmed
                && (rule.project_id == ALL_PROJECTS || visible_projects.contains(&rule.project_id))
            {
                *confirmed_by_project
                    .entry(rule.project_id.clone())
                    .or_default() += 1;
            }
        }
        let confirmed_in = |project: &str| confirmed_by_project.get(project).copied().unwrap_or(0);
        let mut for_all_projects =
            HashMap::from([(caller.answerer().clone(), confirmed_in(ALL_PROJECTS))]);
        let mut others_for_all_projects = 0;
        for person in project_people.values() {
            if for_all_projects.contains_key(person) {
                continue;
            }
            let kept = self
                .inner
                .summaries
                .list_project_rules(
                    &caller.organization_id,
                    ALL_PROJECTS,
                    person.as_str(),
                    false,
                    false,
                )
                .await?
                .len() as u64;
            for_all_projects.insert(person.clone(), kept);
            others_for_all_projects += kept;
        }
        let in_force = |project: &str| {
            confirmed_in(project)
                + project_people
                    .get(project)
                    .and_then(|person| for_all_projects.get(person))
                    .copied()
                    .unwrap_or(0)
        };
        for project in &mut overview.projects {
            project.totals.rules = in_force(&project.project_id);
        }
        overview.totals.rules = match project_id.as_deref() {
            Some(target) => in_force(target),
            None => confirmed_by_project.values().copied().sum::<u64>() + others_for_all_projects,
        };

        let raw_proposals = self
            .inner
            .summaries
            .list_project_rule_proposals(
                &caller.organization_id,
                project_id.as_deref(),
                caller.answerer().as_str(),
            )
            .await?;
        let mut visible_proposals: Vec<_> = raw_proposals
            .into_iter()
            .filter(|proposal| visible_projects.contains(&proposal.project_id))
            .collect();
        if visible_proposals.len() > nessa_conversation_core::project_rules::MAX_RULE_PROPOSALS {
            visible_proposals.truncate(nessa_conversation_core::project_rules::MAX_RULE_PROPOSALS);
            overview.truncated = true;
        }
        overview.proposals = decorate_proposals(&all_rules, visible_proposals);

        let open_questions = self
            .inner
            .summaries
            .open_rule_questions(
                &caller.organization_id,
                project_id.as_deref(),
                caller.answerer().as_str(),
            )
            .await?;
        for question in open_questions {
            if !visible_projects.contains(&question.project_id) {
                continue;
            }
            if let Some(row) = self
                .inner
                .summaries
                .decision_by_ask(Some(&question.conversation_id), &question.ask_id)
                .await?
            {
                if row.outcome.is_none()
                    && !self
                        .admit_decision_rows(&caller, vec![row])
                        .await?
                        .is_empty()
                {
                    overview.next_question = Some(DecisionRuleQuestionView {
                        conversation_id: question.conversation_id,
                        ask_id: question.ask_id,
                        question: question.question,
                    });
                    break;
                }
            }
        }

        overview.helper = self
            .inner
            .summaries
            .helper_settings(
                &caller.organization_id,
                caller.answerer(),
                project_id.as_deref(),
            )
            .await?;
        let notes = self
            .inner
            .summaries
            .list_helper_notes(
                &caller.organization_id,
                caller.answerer(),
                project_id.as_deref(),
            )
            .await?;
        overview.notes = notes.notes;
        overview.notes_truncated = notes.truncated;

        Ok(overview)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_conversation_core::ConversationId;
    use nessa_session_view::view::{AskUndo, OwnerAskChoice};

    fn next_u64(state: &mut u64) -> u64 {
        *state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        *state
    }

    fn sample_ask(ask_id: String, recommended: u8, asked_at_ms: u64) -> OwnerAsk {
        OwnerAsk {
            ask_id,
            question: "Pick a plan?".into(),
            summary: None,
            background: None,
            steps: Vec::new(),
            assumptions: Vec::new(),
            choices: vec![
                OwnerAskChoice {
                    label: "Plan A".into(),
                    consequence: "Fast".into(),
                    undo: Some(AskUndo::Easy),
                    effort: None,
                    pros: Vec::new(),
                    cons: Vec::new(),
                    detail: None,
                    picks: None,
                },
                OwnerAskChoice {
                    label: "Plan B".into(),
                    consequence: "Safe".into(),
                    undo: Some(AskUndo::Costly),
                    effort: None,
                    pros: Vec::new(),
                    cons: Vec::new(),
                    detail: None,
                    picks: None,
                },
            ],
            recommended,
            reason: "Recommended".into(),
            auto_pick: None,
            access: None,
            asked_of: Some("owner".into()),
            asked_at_ms,
            shown_at_ms: Some(asked_at_ms),
            call_pause_ended_at_ms: None,
            kind: nessa_session_view::view::OwnerAskKind::Decision,
            screening_deadline_ms: None,
            stakes: None,
            why_you: None,
        }
    }

    #[test]
    fn spec_dovr_002_overview_equals_log_fold_property_tests() {
        let mut seed = 0x51a7_d0c5_u64;
        let now_ms = 20 * DAY_MS + 12_345;
        let today_start = (now_ms / DAY_MS) * DAY_MS;
        let project_ids = ["default", "payments", "release", "gateway"];
        let known_projects: Vec<ProjectOverviewMeta> = project_ids
            .iter()
            .map(|id| ProjectOverviewMeta {
                project_id: (*id).to_owned(),
                name: if *id == "default" {
                    NO_PROJECT.to_owned()
                } else {
                    (*id).to_owned()
                },
                vision: false,
            })
            .collect();

        for trial in 0..120_u64 {
            let count = (next_u64(&mut seed) % 35) as usize;
            let mut rows = Vec::with_capacity(count);
            for idx in 0..count {
                let project_id = project_ids[(next_u64(&mut seed) % 4) as usize].to_owned();
                let days_ago = next_u64(&mut seed) % 18;
                let at_ms =
                    today_start.saturating_sub(days_ago * DAY_MS) + (next_u64(&mut seed) % DAY_MS);
                let recommended = (next_u64(&mut seed) % 2) as u8;
                let ask_id = format!("{:016x}{:016x}", trial, idx);
                let ask = sample_ask(ask_id, recommended, at_ms.saturating_sub(500));
                let kind = next_u64(&mut seed) % 7;
                let outcome = match kind {
                    0 => Some(OwnerDecisionOutcome::Decided {
                        text: "Plan A".into(),
                        choice: Some(0),
                        at_ms,
                        settled_by: DecisionActor::Pill,
                    }),
                    1 => Some(OwnerDecisionOutcome::Decided {
                        text: "Plan B".into(),
                        choice: Some(1),
                        at_ms,
                        settled_by: DecisionActor::Chat,
                    }),
                    2 => Some(OwnerDecisionOutcome::Decided {
                        text: "Custom".into(),
                        choice: None,
                        at_ms,
                        settled_by: DecisionActor::Voice,
                    }),
                    3 => Some(OwnerDecisionOutcome::Decided {
                        text: "Auto".into(),
                        choice: Some(recommended),
                        at_ms,
                        settled_by: DecisionActor::AutoPick,
                    }),
                    4 => Some(OwnerDecisionOutcome::Returned {
                        reason: "Wrong assumption".into(),
                        at_ms,
                        settled_by: DecisionActor::Pill,
                    }),
                    5 => Some(OwnerDecisionOutcome::Withdrawn { at_ms }),
                    _ => None,
                };
                let reason =
                    (next_u64(&mut seed).is_multiple_of(3)).then(|| format!("reason-{idx}"));
                rows.push(StoredDecisionLogRow {
                    rowid: (count - idx) as i64,
                    conversation_id: ConversationId::new("00000000-0000-4000-8000-000000000001")
                        .unwrap(),
                    organization_id: "org".into(),
                    project_id,
                    asked_of: Some("owner".into()),
                    ask,
                    outcome,
                    settled_by_principal: Some("owner".into()),
                    settled_at_ms: Some(at_ms),
                    reason,
                    explained_at_ms: Some(at_ms + 1_000),
                    changes: Vec::new(),
                    asked_at_ms: at_ms.saturating_sub(500),
                    shown_at_ms: Some(at_ms.saturating_sub(500)),
                    prediction_choice: None,
                    surface_cause: None,
                    reopened_ask_id: None,
                });
            }

            let filters = [
                None,
                Some("default"),
                Some("payments"),
                Some("release"),
                Some("gateway"),
            ];
            for filter in filters {
                let overview = fold_overview(&rows, &known_projects, filter, now_ms);
                assert_eq!(overview.project_id.as_deref(), filter);
                assert_eq!(overview.days.len(), OVERVIEW_DAYS);
                assert_eq!(overview.projects.len(), 4);

                let scoped: Vec<&StoredDecisionLogRow> = rows
                    .iter()
                    .filter(|row| filter.is_none_or(|target| row.project_id == target))
                    .collect();

                let window_start =
                    today_start.saturating_sub(((OVERVIEW_DAYS - 1) as u64) * DAY_MS);
                let in_window = |at_ms: u64| {
                    let bucket = (at_ms / DAY_MS) * DAY_MS;
                    bucket >= window_start && bucket <= today_start
                };

                let mut exp_decided = 0_u64;
                let mut exp_by_you = 0_u64;
                let mut exp_by_helper = 0_u64;
                let mut exp_against = 0_u64;
                let mut exp_sent_back = 0_u64;
                for row in &scoped {
                    match &row.outcome {
                        Some(OwnerDecisionOutcome::Decided {
                            at_ms,
                            settled_by,
                            choice,
                            ..
                        }) if in_window(*at_ms) => {
                            exp_decided += 1;
                            if matches!(
                                settled_by,
                                DecisionActor::Chat | DecisionActor::Pill | DecisionActor::Voice
                            ) {
                                exp_by_you += 1;
                            } else {
                                exp_by_helper += 1;
                            }
                            if *choice != Some(row.ask.recommended) {
                                exp_against += 1;
                            }
                        }
                        Some(OwnerDecisionOutcome::Returned { at_ms, .. }) if in_window(*at_ms) => {
                            exp_sent_back += 1;
                        }
                        _ => {}
                    }
                }
                assert_eq!(overview.totals.decided, exp_decided);
                assert_eq!(overview.totals.by_you, exp_by_you);
                assert_eq!(overview.totals.by_helper, exp_by_helper);
                assert_eq!(
                    overview.totals.by_you + overview.totals.by_helper,
                    exp_decided
                );
                assert_eq!(overview.totals.against, exp_against);
                assert_eq!(overview.totals.sent_back, exp_sent_back);

                let days_by_you: u64 = overview.days.iter().map(|bucket| bucket.by_you).sum();
                let days_by_helper: u64 = overview.days.iter().map(|bucket| bucket.by_helper).sum();
                assert_eq!(days_by_you, overview.totals.by_you);
                assert_eq!(days_by_helper, overview.totals.by_helper);
                assert_eq!(days_by_you + days_by_helper, overview.totals.decided);

                let mut exp_recent: Vec<(u64, i64, &str)> = scoped
                    .iter()
                    .filter_map(|row| match &row.outcome {
                        Some(OwnerDecisionOutcome::Decided { at_ms, .. })
                        | Some(OwnerDecisionOutcome::Returned { at_ms, .. }) => {
                            Some((*at_ms, row.rowid, row.ask.ask_id.as_str()))
                        }
                        _ => None,
                    })
                    .collect();
                let exp_recent_total = exp_recent.len();
                assert_eq!(
                    overview.recent.len(),
                    exp_recent_total.min(MAX_OVERVIEW_RECENT)
                );
                assert_eq!(overview.truncated, exp_recent_total > MAX_OVERVIEW_RECENT);
                exp_recent
                    .sort_by(|left, right| right.0.cmp(&left.0).then_with(|| right.1.cmp(&left.1)));
                let exp_recent_ids: Vec<&str> = exp_recent
                    .into_iter()
                    .take(MAX_OVERVIEW_RECENT)
                    .map(|(_, _, ask_id)| ask_id)
                    .collect();
                let actual_recent_ids: Vec<&str> = overview
                    .recent
                    .iter()
                    .map(|entry| entry.ask_id.as_str())
                    .collect();
                assert_eq!(actual_recent_ids, exp_recent_ids);

                let sum_projects_decided: u64 =
                    overview.projects.iter().map(|p| p.totals.decided).sum();
                let all_windowed_decided = rows
                    .iter()
                    .filter(|row| {
                        matches!(
                            row.outcome,
                            Some(OwnerDecisionOutcome::Decided { at_ms, .. }) if in_window(at_ms)
                        )
                    })
                    .count() as u64;
                assert_eq!(sum_projects_decided, all_windowed_decided);

                for bucket in &overview.days {
                    let expected_you = scoped
                        .iter()
                        .filter(|row| {
                            matches!(
                                &row.outcome,
                                Some(OwnerDecisionOutcome::Decided { at_ms, settled_by, .. })
                                    if (*at_ms / DAY_MS) * DAY_MS == bucket.day_ms
                                        && matches!(
                                            settled_by,
                                            DecisionActor::Chat | DecisionActor::Pill | DecisionActor::Voice
                                        )
                            )
                        })
                        .count() as u64;
                    let expected_helper = scoped
                        .iter()
                        .filter(|row| {
                            matches!(
                                &row.outcome,
                                Some(OwnerDecisionOutcome::Decided { at_ms, settled_by, .. })
                                    if (*at_ms / DAY_MS) * DAY_MS == bucket.day_ms
                                        && !matches!(
                                            settled_by,
                                            DecisionActor::Chat | DecisionActor::Pill | DecisionActor::Voice
                                        )
                            )
                        })
                        .count() as u64;
                    assert_eq!(bucket.by_you, expected_you);
                    assert_eq!(bucket.by_helper, expected_helper);
                }
            }
        }
    }

    #[test]
    fn spec_dovr_002_overview_totals_and_projects_match_14_day_window() {
        let now_ms = 40 * DAY_MS + 12_345;
        let today_start = day_bucket_start(now_ms, DAY_MS);
        let window_start = today_start - 13 * DAY_MS;

        let row_in_project =
            |rowid: i64, project_id: &str, ask_id: &str, outcome: OwnerDecisionOutcome| {
                let at_ms = match &outcome {
                    OwnerDecisionOutcome::Decided { at_ms, .. }
                    | OwnerDecisionOutcome::Returned { at_ms, .. }
                    | OwnerDecisionOutcome::Replaced { at_ms, .. }
                    | OwnerDecisionOutcome::Withdrawn { at_ms } => *at_ms,
                };
                let mut row = stored_row(rowid, ask_id, Some(outcome), Some(at_ms), None);
                row.project_id = project_id.to_owned();
                row
            };

        let legacy_rows = vec![
            row_in_project(
                1,
                "legacy",
                "legacy-14d",
                OwnerDecisionOutcome::Decided {
                    text: "Plan A".into(),
                    choice: Some(0),
                    at_ms: today_start - 14 * DAY_MS + 1_000,
                    settled_by: DecisionActor::Pill,
                },
            ),
            row_in_project(
                2,
                "legacy",
                "legacy-30d",
                OwnerDecisionOutcome::Decided {
                    text: "Plan B".into(),
                    choice: Some(1),
                    at_ms: today_start - 30 * DAY_MS,
                    settled_by: DecisionActor::AutoPick,
                },
            ),
            row_in_project(
                3,
                "legacy",
                "legacy-ret-20d",
                OwnerDecisionOutcome::Returned {
                    reason: "Missing detail".into(),
                    at_ms: today_start - 20 * DAY_MS,
                    settled_by: DecisionActor::Pill,
                },
            ),
        ];
        let legacy_overview = fold_overview(&legacy_rows, &[], None, now_ms);
        assert_eq!(legacy_overview.totals, DecisionOverviewTotals::default());
        assert!(legacy_overview
            .days
            .iter()
            .all(|day| day.by_you == 0 && day.by_helper == 0));
        assert_eq!(legacy_overview.projects.len(), 1);
        assert_eq!(legacy_overview.projects[0].project_id, "legacy");
        assert_eq!(legacy_overview.projects[0].totals.decided, 0);
        assert_eq!(legacy_overview.projects[0].totals.sent_back, 0);
        assert_eq!(legacy_overview.recent.len(), 3);
        assert_eq!(legacy_overview.recent[0].ask_id, "legacy-14d");

        let boundary_rows = vec![
            row_in_project(
                10,
                "bounds",
                "before-start",
                OwnerDecisionOutcome::Decided {
                    text: "Plan B".into(),
                    choice: Some(1),
                    at_ms: window_start - 1,
                    settled_by: DecisionActor::Pill,
                },
            ),
            row_in_project(
                11,
                "bounds",
                "at-start",
                OwnerDecisionOutcome::Decided {
                    text: "Plan B".into(),
                    choice: Some(1),
                    at_ms: window_start,
                    settled_by: DecisionActor::Pill,
                },
            ),
            row_in_project(
                12,
                "bounds",
                "end-of-today",
                OwnerDecisionOutcome::Decided {
                    text: "Plan A".into(),
                    choice: Some(0),
                    at_ms: today_start + DAY_MS - 1,
                    settled_by: DecisionActor::AutoPick,
                },
            ),
            row_in_project(
                13,
                "bounds",
                "tomorrow-skew",
                OwnerDecisionOutcome::Decided {
                    text: "Plan A".into(),
                    choice: Some(0),
                    at_ms: today_start + DAY_MS,
                    settled_by: DecisionActor::Chat,
                },
            ),
            row_in_project(
                14,
                "bounds",
                "ret-before-start",
                OwnerDecisionOutcome::Returned {
                    reason: "Too old".into(),
                    at_ms: window_start - 1,
                    settled_by: DecisionActor::Pill,
                },
            ),
            row_in_project(
                15,
                "bounds",
                "ret-at-start",
                OwnerDecisionOutcome::Returned {
                    reason: "In window start".into(),
                    at_ms: window_start,
                    settled_by: DecisionActor::Pill,
                },
            ),
            row_in_project(
                16,
                "bounds",
                "ret-end-of-today",
                OwnerDecisionOutcome::Returned {
                    reason: "In window end".into(),
                    at_ms: today_start + DAY_MS - 1,
                    settled_by: DecisionActor::Pill,
                },
            ),
            row_in_project(
                17,
                "bounds",
                "ret-tomorrow",
                OwnerDecisionOutcome::Returned {
                    reason: "Future skew".into(),
                    at_ms: today_start + DAY_MS,
                    settled_by: DecisionActor::Pill,
                },
            ),
        ];

        let mut combined_rows = legacy_rows;
        combined_rows.extend(boundary_rows);

        let all_overview = fold_overview(&combined_rows, &[], None, now_ms);
        assert_eq!(all_overview.totals.decided, 2);
        assert_eq!(all_overview.totals.by_you, 1);
        assert_eq!(all_overview.totals.by_helper, 1);
        assert_eq!(all_overview.totals.against, 1);
        assert_eq!(all_overview.totals.sent_back, 2);
        assert_eq!(all_overview.days[0].day_ms, window_start);
        assert_eq!(all_overview.days[0].by_you, 1);
        assert_eq!(all_overview.days[0].by_helper, 0);
        assert_eq!(all_overview.days[OVERVIEW_DAYS - 1].day_ms, today_start);
        assert_eq!(all_overview.days[OVERVIEW_DAYS - 1].by_you, 0);
        assert_eq!(all_overview.days[OVERVIEW_DAYS - 1].by_helper, 1);
        assert_eq!(
            all_overview.days.iter().map(|d| d.by_you).sum::<u64>(),
            all_overview.totals.by_you
        );
        assert_eq!(
            all_overview.days.iter().map(|d| d.by_helper).sum::<u64>(),
            all_overview.totals.by_helper
        );
        assert_eq!(
            all_overview
                .days
                .iter()
                .map(|d| d.by_you + d.by_helper)
                .sum::<u64>(),
            all_overview.totals.decided
        );

        let bounds_project = all_overview
            .projects
            .iter()
            .find(|project| project.project_id == "bounds")
            .expect("bounds project present");
        let legacy_project = all_overview
            .projects
            .iter()
            .find(|project| project.project_id == "legacy")
            .expect("legacy project present");
        assert_eq!(bounds_project.totals, all_overview.totals);
        assert_eq!(legacy_project.totals, DecisionOverviewTotals::default());
        assert_eq!(
            all_overview
                .projects
                .iter()
                .map(|p| p.totals.decided)
                .sum::<u64>(),
            all_overview.totals.decided
        );

        let filtered_legacy = fold_overview(&combined_rows, &[], Some("legacy"), now_ms);
        assert_eq!(filtered_legacy.totals, DecisionOverviewTotals::default());
        assert_eq!(
            filtered_legacy
                .days
                .iter()
                .map(|d| d.by_you + d.by_helper)
                .sum::<u64>(),
            0
        );
        assert_eq!(filtered_legacy.recent.len(), 3);
    }

    fn stored_row(
        rowid: i64,
        ask_id: &str,
        outcome: Option<OwnerDecisionOutcome>,
        settled_at_ms: Option<u64>,
        reason: Option<&str>,
    ) -> StoredDecisionLogRow {
        StoredDecisionLogRow {
            rowid,
            conversation_id: ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap(),
            organization_id: "org".into(),
            project_id: "default".into(),
            asked_of: Some("owner".into()),
            ask: sample_ask(ask_id.to_owned(), 0, 50),
            outcome,
            settled_by_principal: Some("owner".into()),
            settled_at_ms,
            reason: reason.map(ToOwned::to_owned),
            explained_at_ms: reason.map(|_| 600),
            changes: Vec::new(),
            asked_at_ms: 50,
            shown_at_ms: Some(50),
            prediction_choice: None,
            surface_cause: None,
            reopened_ask_id: None,
        }
    }

    #[test]
    fn spec_dovr_002_overview_recent_sorts_by_settlement_time_before_truncating() {
        let mut rows = Vec::new();
        rows.push(stored_row(24, "pending-ask", None, None, None));
        rows.push(stored_row(
            23,
            "withdrawn-ask",
            Some(OwnerDecisionOutcome::Withdrawn { at_ms: 999 }),
            Some(999),
            None,
        ));
        rows.push(stored_row(
            22,
            "replaced-ask",
            Some(OwnerDecisionOutcome::Replaced {
                by: "ask-21".into(),
                at_ms: 998,
            }),
            Some(998),
            None,
        ));
        for index in (2..=21_i64).rev() {
            let ask_id = format!("ask-{index:02}");
            let at_ms = if index == 15 {
                450
            } else {
                100 + (index as u64 - 2) * 10
            };
            let outcome = if index == 15 {
                OwnerDecisionOutcome::Returned {
                    reason: "Need staging metrics".into(),
                    at_ms,
                    settled_by: DecisionActor::Pill,
                }
            } else {
                OwnerDecisionOutcome::Decided {
                    text: "Plan A".into(),
                    choice: Some(0),
                    at_ms,
                    settled_by: DecisionActor::Pill,
                }
            };
            rows.push(stored_row(index, &ask_id, Some(outcome), Some(at_ms), None));
        }
        rows.push(stored_row(
            1,
            "ask-01",
            Some(OwnerDecisionOutcome::Decided {
                text: "Plan B".into(),
                choice: Some(1),
                at_ms: 500,
                settled_by: DecisionActor::Pill,
            }),
            Some(500),
            Some("Keep Mondays quiet"),
        ));

        let overview = fold_overview(&rows, &[], None, 1_000);
        assert_eq!(overview.recent.len(), MAX_OVERVIEW_RECENT);
        assert!(overview.truncated);
        assert_eq!(overview.recent[0].ask_id, "ask-01");
        assert_eq!(overview.recent[0].by, DecisionRecentActor::You);
        assert_eq!(overview.recent[0].answer, "Plan B");
        assert!(overview.recent[0].against);
        assert_eq!(
            overview.recent[0].taught.as_deref(),
            Some("Said \u{201C}Keep Mondays quiet\u{201D}")
        );
        assert_eq!(overview.recent[1].ask_id, "ask-15");
        assert_eq!(overview.recent[1].by, DecisionRecentActor::SentBack);
        assert_eq!(overview.recent[1].answer, "Need staging metrics");

        let mut expected_ids = vec!["ask-01".to_owned(), "ask-15".to_owned()];
        for index in (3..=21_i64).rev() {
            if index != 15 {
                expected_ids.push(format!("ask-{index:02}"));
            }
        }
        assert_eq!(expected_ids.len(), MAX_OVERVIEW_RECENT);
        let actual_ids: Vec<String> = overview.recent.iter().map(|r| r.ask_id.clone()).collect();
        assert_eq!(actual_ids, expected_ids);
        assert!(!actual_ids.iter().any(|id| id == "ask-02"));
        assert!(!actual_ids.iter().any(|id| id == "withdrawn-ask"));
        assert!(!actual_ids.iter().any(|id| id == "replaced-ask"));
        assert!(!actual_ids.iter().any(|id| id == "pending-ask"));
    }

    #[test]
    fn spec_dovr_002_overview_recent_tie_breaks_deterministically_on_equal_settlement_time() {
        let rows = vec![
            stored_row(
                10,
                "tie-mid-returned",
                Some(OwnerDecisionOutcome::Returned {
                    reason: "Check logs".into(),
                    at_ms: 300,
                    settled_by: DecisionActor::Pill,
                }),
                Some(300),
                None,
            ),
            stored_row(
                30,
                "tie-high-decided",
                Some(OwnerDecisionOutcome::Decided {
                    text: "Plan A".into(),
                    choice: Some(0),
                    at_ms: 300,
                    settled_by: DecisionActor::Pill,
                }),
                Some(300),
                None,
            ),
            stored_row(
                5,
                "tie-low-decided",
                Some(OwnerDecisionOutcome::Decided {
                    text: "Plan B".into(),
                    choice: Some(1),
                    at_ms: 300,
                    settled_by: DecisionActor::Chat,
                }),
                Some(300),
                None,
            ),
            stored_row(
                1,
                "later-settled",
                Some(OwnerDecisionOutcome::Decided {
                    text: "Plan A".into(),
                    choice: Some(0),
                    at_ms: 400,
                    settled_by: DecisionActor::AutoPick,
                }),
                Some(400),
                None,
            ),
        ];

        let overview = fold_overview(&rows, &[], None, 1_000);
        let ids: Vec<&str> = overview.recent.iter().map(|r| r.ask_id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                "later-settled",
                "tie-high-decided",
                "tie-mid-returned",
                "tie-low-decided",
            ]
        );
    }

    #[test]
    fn spec_dovr_002_fold_overview_preserves_unknown_project_filter_scope() {
        let now_ms = 20 * DAY_MS + 12_345;
        let mut payments_row = stored_row(
            2,
            "pay-01",
            Some(OwnerDecisionOutcome::Decided {
                text: "Plan A".into(),
                choice: Some(0),
                at_ms: now_ms - DAY_MS,
                settled_by: DecisionActor::Pill,
            }),
            Some(now_ms - DAY_MS),
            None,
        );
        payments_row.project_id = "payments".into();
        let default_row = stored_row(
            1,
            "def-01",
            Some(OwnerDecisionOutcome::Decided {
                text: "Plan B".into(),
                choice: Some(1),
                at_ms: now_ms - 2 * DAY_MS,
                settled_by: DecisionActor::Chat,
            }),
            Some(now_ms - 2 * DAY_MS),
            None,
        );
        let rows = vec![payments_row, default_row];
        let known_projects = vec![
            ProjectOverviewMeta {
                project_id: "default".into(),
                name: NO_PROJECT.into(),
                vision: false,
            },
            ProjectOverviewMeta {
                project_id: "payments".into(),
                name: "Payments".into(),
                vision: false,
            },
        ];

        let overview = fold_overview(&rows, &known_projects, Some("missing"), now_ms);
        assert_eq!(overview.project_id.as_deref(), Some("missing"));
        assert_eq!(overview.totals, DecisionOverviewTotals::default());
        assert_eq!(overview.days.len(), OVERVIEW_DAYS);
        assert!(overview
            .days
            .iter()
            .all(|day| day.by_you == 0 && day.by_helper == 0));
        assert!(overview.recent.is_empty());
        assert_eq!(overview.projects.len(), 2);
        assert!(overview
            .projects
            .iter()
            .any(|project| project.project_id == "payments" && project.totals.decided == 1));
        assert!(overview
            .projects
            .iter()
            .any(|project| project.project_id == "default" && project.totals.decided == 1));

        let forbidden_overview = fold_overview(&rows, &[], Some("missing"), now_ms);
        assert_eq!(forbidden_overview.project_id.as_deref(), Some("missing"));
        assert_eq!(forbidden_overview.totals, DecisionOverviewTotals::default());
        assert_eq!(forbidden_overview.days.len(), OVERVIEW_DAYS);
        assert!(forbidden_overview
            .days
            .iter()
            .all(|day| day.by_you == 0 && day.by_helper == 0));
        assert!(forbidden_overview.recent.is_empty());
        assert_eq!(forbidden_overview.projects.len(), 2);
    }

    struct GatedSummaries {
        inner: std::sync::Arc<crate::conversation_test_support::MemorySummaries>,
        gate: std::sync::Mutex<
            Option<(
                tokio::sync::oneshot::Sender<()>,
                tokio::sync::oneshot::Receiver<()>,
            )>,
        >,
    }

    impl crate::application::ConversationSummaries for GatedSummaries {
        fn bind_answer(
            &self,
            id: &ConversationId,
            ask_id: &str,
            attempt: crate::application::AnswerAttempt,
        ) -> crate::application::ConversationFuture<'_, ()> {
            self.inner.bind_answer(id, ask_id, attempt)
        }

        fn answer_attempt(
            &self,
            id: &ConversationId,
            ask_id: &str,
        ) -> crate::application::ConversationFuture<'_, Option<crate::application::AnswerAttempt>>
        {
            self.inner.answer_attempt(id, ask_id)
        }

        fn load(
            &self,
            id: &ConversationId,
        ) -> crate::application::ConversationFuture<
            '_,
            Option<nessa_session_view::domain::ConversationSummary>,
        > {
            self.inner.load(id)
        }

        fn record(
            &self,
            id: &ConversationId,
            summary: nessa_session_view::domain::ConversationSummary,
            project_id: &str,
            settled_by_principal: Option<&str>,
        ) -> crate::application::ConversationFuture<'_, ()> {
            self.inner
                .record(id, summary, project_id, settled_by_principal)
        }

        fn erase(&self, id: &ConversationId) -> crate::application::ConversationFuture<'_, ()> {
            self.inner.erase(id)
        }

        fn decisions(
            &self,
            id: &ConversationId,
        ) -> crate::application::ConversationFuture<'_, crate::application::DecisionsRead> {
            self.inner.decisions(id)
        }

        fn auto_picks_waiting(
            &self,
        ) -> crate::application::ConversationFuture<'_, Vec<crate::application::WaitingAutoPick>>
        {
            self.inner.auto_picks_waiting()
        }

        fn asks_waiting(
            &self,
        ) -> crate::application::ConversationFuture<
            '_,
            Vec<(ConversationId, nessa_auth_ports::domain::PrincipalId)>,
        > {
            self.inner.asks_waiting()
        }

        fn pause_auto_pick(
            &self,
            id: &ConversationId,
            ask_id: &str,
            paused_at_ms: Option<u64>,
        ) -> crate::application::ConversationFuture<'_, bool> {
            self.inner.pause_auto_pick(id, ask_id, paused_at_ms)
        }

        fn stamp_call_pause_ended(
            &self,
            organization: &nessa_auth_ports::domain::OrganizationId,
            owner: &nessa_auth_ports::domain::PrincipalId,
            ended_at_ms: u64,
        ) -> crate::application::ConversationFuture<'_, Vec<ConversationId>> {
            self.inner
                .stamp_call_pause_ended(organization, owner, ended_at_ms)
        }

        fn waiting_asks_for_person(
            &self,
            organization: &nessa_auth_ports::domain::OrganizationId,
            person: &nessa_auth_ports::domain::PrincipalId,
        ) -> crate::application::ConversationFuture<'_, Vec<crate::application::WaitingPersonAsk>>
        {
            self.inner.waiting_asks_for_person(organization, person)
        }

        fn decision_log_all(
            &self,
            organization: &nessa_auth_ports::domain::OrganizationId,
            principal: &nessa_auth_ports::domain::PrincipalId,
            project_id: Option<&str>,
        ) -> crate::application::ConversationFuture<'_, Vec<StoredDecisionLogRow>> {
            let gate = self.gate.lock().unwrap().take();
            let organization = organization.clone();
            let principal = principal.clone();
            let project_id = project_id.map(ToOwned::to_owned);
            let inner = std::sync::Arc::clone(&self.inner);
            Box::pin(async move {
                if let Some((entered, release)) = gate {
                    let _ = entered.send(());
                    let _ = release.await;
                }
                inner
                    .decision_log_all(&organization, &principal, project_id.as_deref())
                    .await
            })
        }
    }

    #[tokio::test]
    async fn spec_dovr_002_decision_overview_does_not_deadlock_behind_export_hold() {
        use std::sync::Arc;
        use std::time::Duration;

        use crate::application::{ConversationDependencies, ConversationLimits};
        use crate::conversation_test_support::{
            access_policy, claude_erasers, in_process_environment, only,
            runtime_message_commit_clock, AcceptingCreationAudit, AcceptingDeletionAudit,
            AcceptingModeAudit, InMemoryStorage, MemoryListing, MemoryRepository, MemorySummaries,
            Provider, ProviderFactory, RecordingFileLinkAudit, RecordingTurnOriginAudit, TestClock,
            DELETION_BUDGETS,
        };
        use nessa_auth_ports::domain::{OrganizationId, PrincipalId};

        let (entered_tx, entered_rx) = tokio::sync::oneshot::channel();
        let (release_tx, release_rx) = tokio::sync::oneshot::channel();

        let provider = Arc::new(ProviderFactory::default());
        let repository = Arc::new(MemoryRepository::default());
        let storage = Arc::new(InMemoryStorage::new());
        let inner_summaries = Arc::new(MemorySummaries::default());
        let gated_summaries = Arc::new(GatedSummaries {
            inner: Arc::clone(&inner_summaries),
            gate: std::sync::Mutex::new(Some((entered_tx, release_rx))),
        });
        let service = ConversationService::new(
            ConversationDependencies {
                input_files: None,
                access_policy: access_policy(),
                agents: only(Arc::new(Provider::new(provider))),
                storage,
                metadata: repository.clone(),
                mode_audit: Arc::new(AcceptingModeAudit),
                creation_audit: Arc::new(AcceptingCreationAudit),
                file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
                turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
                attachments: None,
                summaries: gated_summaries,
                listing: Arc::new(MemoryListing {
                    repository,
                    summaries: inner_summaries,
                }),
                deletion_audit: Arc::new(AcceptingDeletionAudit),
                provider_sessions: claude_erasers(),
                deletion_budgets: DELETION_BUDGETS,
                message_commit_clock: runtime_message_commit_clock(),
                clock: Arc::new(TestClock),
                environment: in_process_environment(),
            },
            ConversationLimits::default(),
            Some("/workspace".into()),
        )
        .unwrap();

        let caller = ConversationCaller {
            organization_id: OrganizationId::new("org").unwrap(),
            principal_id: PrincipalId::new("owner").unwrap(),
            surface_id: "desktop".into(),
            action_id: "overview-deadlock-test".into(),
            person: None,
        };

        let overview_service = service.clone();
        let overview_task =
            tokio::spawn(async move { overview_service.decision_overview(caller, None).await });

        entered_rx.await.unwrap();

        let export_service = service.clone();
        let export_task = tokio::spawn(async move { export_service.hold_for_export().await });

        while service.inner.admission.try_read().is_ok() {
            tokio::task::yield_now().await;
        }
        assert!(!export_task.is_finished());

        release_tx.send(()).unwrap();

        let overview = tokio::time::timeout(Duration::from_secs(2), overview_task)
            .await
            .expect("decision_overview deadlocked behind hold_for_export")
            .unwrap()
            .unwrap();
        assert!(overview.projects.is_empty());

        let hold = tokio::time::timeout(Duration::from_secs(2), export_task)
            .await
            .expect("hold_for_export timed out after decision_overview")
            .unwrap()
            .unwrap();
        drop(hold);
        assert!(service.admit().await.is_ok());
    }

    fn validation_test_service_and_caller() -> (ConversationService, ConversationCaller) {
        use std::sync::Arc;

        use crate::application::{ConversationDependencies, ConversationLimits};
        use crate::conversation_test_support::{
            access_policy, claude_erasers, in_process_environment, only,
            runtime_message_commit_clock, AcceptingCreationAudit, AcceptingDeletionAudit,
            AcceptingModeAudit, InMemoryStorage, MemoryListing, MemoryRepository, MemorySummaries,
            Provider, ProviderFactory, RecordingFileLinkAudit, RecordingTurnOriginAudit, TestClock,
            DELETION_BUDGETS,
        };
        use nessa_auth_ports::domain::{OrganizationId, PrincipalId};

        let provider = Arc::new(ProviderFactory::default());
        let repository = Arc::new(MemoryRepository::default());
        let storage = Arc::new(InMemoryStorage::new());
        let summaries = Arc::new(MemorySummaries::default());
        let service = ConversationService::new(
            ConversationDependencies {
                input_files: None,
                access_policy: access_policy(),
                agents: only(Arc::new(Provider::new(provider))),
                storage,
                metadata: repository.clone(),
                mode_audit: Arc::new(AcceptingModeAudit),
                creation_audit: Arc::new(AcceptingCreationAudit),
                file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
                turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
                attachments: None,
                summaries: summaries.clone(),
                listing: Arc::new(MemoryListing {
                    repository,
                    summaries,
                }),
                deletion_audit: Arc::new(AcceptingDeletionAudit),
                provider_sessions: claude_erasers(),
                deletion_budgets: DELETION_BUDGETS,
                message_commit_clock: runtime_message_commit_clock(),
                clock: Arc::new(TestClock),
                environment: in_process_environment(),
            },
            ConversationLimits::default(),
            Some("/workspace".into()),
        )
        .unwrap();
        let caller = ConversationCaller {
            organization_id: OrganizationId::new("org").unwrap(),
            principal_id: PrincipalId::new("owner").unwrap(),
            surface_id: "desktop".into(),
            action_id: "decision-validation-test".into(),
            person: None,
        };
        (service, caller)
    }

    #[tokio::test]
    async fn decision_overview_validates_project_id_bounds() {
        let (service, caller) = validation_test_service_and_caller();
        assert!(matches!(
            service
                .decision_overview(caller.clone(), Some(String::new()))
                .await,
            Err(ConversationError::InvalidInput)
        ));
        assert!(matches!(
            service
                .decision_overview(
                    caller.clone(),
                    Some("a".repeat(MAX_DECISION_PROJECT_ID_CHARS + 1)),
                )
                .await,
            Err(ConversationError::InvalidInput)
        ));
        let max_valid = "a".repeat(MAX_DECISION_PROJECT_ID_CHARS);
        let overview = service
            .decision_overview(caller, Some(max_valid.clone()))
            .await
            .expect("128-char projectId should be accepted");
        assert_eq!(overview.project_id.as_deref(), Some(max_valid.as_str()));
    }

    #[tokio::test]
    async fn decision_log_validates_project_id_and_cursor_bounds() {
        let (service, caller) = validation_test_service_and_caller();
        assert!(matches!(
            service
                .decision_log(caller.clone(), Some(String::new()), None, None)
                .await,
            Err(ConversationError::InvalidInput)
        ));
        assert!(matches!(
            service
                .decision_log(
                    caller.clone(),
                    Some("a".repeat(MAX_DECISION_PROJECT_ID_CHARS + 1)),
                    None,
                    None,
                )
                .await,
            Err(ConversationError::InvalidInput)
        ));
        assert!(matches!(
            service
                .decision_log(caller.clone(), None, Some(String::new()), None)
                .await,
            Err(ConversationError::InvalidInput)
        ));
        assert!(matches!(
            service
                .decision_log(
                    caller.clone(),
                    None,
                    Some(format!("{}1", "0".repeat(MAX_DECISION_CURSOR_CHARS))),
                    None,
                )
                .await,
            Err(ConversationError::InvalidInput)
        ));
        let padded_leading_zero = format!("{}1", "0".repeat(MAX_DECISION_CURSOR_CHARS - 1));
        for invalid_cursor in [
            "0",
            "01",
            padded_leading_zero.as_str(),
            "-1",
            " 1 ",
            "+1",
            "9999999999999999999999999",
            "9223372036854775808",
        ] {
            assert!(
                matches!(
                    service
                        .decision_log(caller.clone(), None, Some(invalid_cursor.to_string()), None)
                        .await,
                    Err(ConversationError::InvalidInput)
                ),
                "cursor {invalid_cursor:?} should be rejected"
            );
        }
        let max_project = "a".repeat(MAX_DECISION_PROJECT_ID_CHARS);
        let max_cursor = i64::MAX.to_string();
        let page = service
            .decision_log(caller, Some(max_project), Some(max_cursor), None)
            .await
            .expect("128-char projectId and i64::MAX cursor should be accepted");
        assert!(page.rows.is_empty());
    }

    #[test]
    fn spec_dovr_002_overview_recent_uses_non_empty_fallback_for_blank_settlements() {
        let rows = vec![
            stored_row(
                4,
                "00000000000000000000000000000004",
                Some(OwnerDecisionOutcome::Decided {
                    text: String::new(),
                    choice: None,
                    at_ms: 400,
                    settled_by: DecisionActor::Chat,
                }),
                Some(400),
                None,
            ),
            stored_row(
                3,
                "00000000000000000000000000000003",
                Some(OwnerDecisionOutcome::Decided {
                    text: "   ".into(),
                    choice: None,
                    at_ms: 300,
                    settled_by: DecisionActor::Chat,
                }),
                Some(300),
                None,
            ),
            stored_row(
                2,
                "00000000000000000000000000000002",
                Some(OwnerDecisionOutcome::Returned {
                    reason: String::new(),
                    at_ms: 200,
                    settled_by: DecisionActor::Pill,
                }),
                Some(200),
                None,
            ),
            stored_row(
                1,
                "00000000000000000000000000000001",
                Some(OwnerDecisionOutcome::Returned {
                    reason: "   ".into(),
                    at_ms: 100,
                    settled_by: DecisionActor::Pill,
                }),
                Some(100),
                None,
            ),
        ];

        let overview = fold_overview(&rows, &[], None, 1_000);
        assert_eq!(overview.recent.len(), 4);
        assert_eq!(overview.recent[0].answer, "Answered");
        assert_eq!(overview.recent[0].by, DecisionRecentActor::You);
        assert_eq!(overview.recent[1].answer, "Answered");
        assert_eq!(overview.recent[1].by, DecisionRecentActor::You);
        assert_eq!(overview.recent[2].answer, "Sent back");
        assert_eq!(overview.recent[2].by, DecisionRecentActor::SentBack);
        assert_eq!(overview.recent[3].answer, "Sent back");
        assert_eq!(overview.recent[3].by, DecisionRecentActor::SentBack);
    }

    #[tokio::test]
    async fn explain_decision_rejects_malformed_ask_id() {
        let (service, caller) = validation_test_service_and_caller();
        let valid_hex = "a".repeat(32);
        let invalid_ids = [
            String::new(),
            format!("  {valid_hex}  "),
            format!(" {valid_hex}"),
            format!("{valid_hex} "),
            "A".repeat(32),
            "not-a-valid-hex-id".to_owned(),
            "a".repeat(31),
            "a".repeat(33),
        ];
        for invalid_id in invalid_ids {
            assert!(
                matches!(
                    service
                        .explain_decision(caller.clone(), None, invalid_id.clone(), "Reason".into())
                        .await,
                    Err(ConversationError::InvalidInput)
                ),
                "ask_id {invalid_id:?} should be rejected with InvalidInput"
            );
        }
    }
}
