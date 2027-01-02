use crate::conversation::application::{
    ConversationCaller, ConversationError, ConversationFuture, ConversationService, HostNoteError,
    HostNoteGate, HostNoteVerdicts,
};
use nessa_auth::domain::{Owner, OwnerRef};
use nessa_deployment::application::each_run;
use nessa_issues::application::{IssuesService, NoteOutbox, OutboxRow, OutboxState};
use nessa_issues::domain::{AssignmentId, EntryId, IssueId, ThreadId};
use nessa_sdk::permissions::ActionContext;
use nessa_sdk::sessions::{
    HostMark, NoteRecord, NoteRetirementReason, NoteState, NoteText, NoteWithdrawal,
};
use nessa_session_view::{domain::ConversationId, view::ISSUES_SURFACE};
use nessa_timer::again::contained;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

const MARK_KIND: &str = "issue";
const REQUEST_PREFIX: &str = "issnote:";
const POLL: Duration = Duration::from_secs(1);
const BATCH: usize = 8;
const SWEEP_AFTER_MS: i64 = 60 * 60 * 1000;
const SWEEP_EVERY: Duration = Duration::from_secs(60);
const RATE_BACKOFF_MS: i64 = 5_000;
const MAX_BACKOFF_MS: i64 = 5 * 60 * 1000;
const EXPIRED_AFTER_MS: i64 = NoteRecord::PENDING_LIFETIME_MS as i64 + 60_000;
const CUT_NOTE: &str = "\n\n[Cut here. The whole comment is on the issue.]";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct IssueMark {
    pub(super) issue: IssueId,
    pub(super) entry: EntryId,
    pub(super) assignment: AssignmentId,
}

impl IssueMark {
    fn of(row: &OutboxRow) -> Self {
        Self {
            issue: row.issue.clone(),
            entry: row.entry.clone(),
            assignment: row.assignment,
        }
    }

    pub(super) fn key(&self) -> String {
        format!(
            "{}/{}/{}",
            self.issue.as_str(),
            self.entry.as_str(),
            self.assignment.0
        )
    }

    pub(super) fn mark(&self) -> Option<HostMark> {
        HostMark::new(MARK_KIND, self.key()).ok()
    }

    pub(super) fn parse(mark: &HostMark) -> Option<Self> {
        if mark.kind() != MARK_KIND {
            return None;
        }
        let mut parts = mark.key().split('/');
        let issue = IssueId::new(parts.next()?).ok()?;
        let entry = EntryId::new(parts.next()?).ok()?;
        let assignment = AssignmentId(parts.next()?.parse().ok()?);
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            issue,
            entry,
            assignment,
        })
    }
}

pub(super) fn note_text(row: &OutboxRow) -> String {
    let body = row.body.as_str();
    if body.len() <= NoteText::MAX_BYTES {
        return body.to_owned();
    }
    let mut cut = NoteText::MAX_BYTES - CUT_NOTE.len();
    while !body.is_char_boundary(cut) {
        cut -= 1;
    }
    format!("{}{CUT_NOTE}", &body[..cut])
}

fn access(row: &OutboxRow, mark: &IssueMark) -> ConversationCaller {
    ConversationCaller {
        organization_id: row.owner.organization().clone(),
        principal_id: row.actor_principal.clone(),
        surface_id: row.actor_surface.clone(),
        action_id: format!("{REQUEST_PREFIX}{}", mark.key()),
        person: None,
    }
}

pub(super) struct IssueNotes {
    outbox: Arc<dyn NoteOutbox>,
    issues: Arc<IssuesService>,
    conversations: OnceLock<ConversationService>,
    clock: Arc<dyn Fn() -> i64 + Send + Sync>,
}

impl IssueNotes {
    pub(super) fn new(outbox: Arc<dyn NoteOutbox>, issues: Arc<IssuesService>) -> Arc<Self> {
        Arc::new(Self {
            outbox,
            issues,
            conversations: OnceLock::new(),
            clock: Arc::new(|| {
                nessa_timer::clock::wall_now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |elapsed| {
                        i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
                    })
            }),
        })
    }

    pub(super) fn note_gate(&self) -> Arc<dyn HostNoteGate> {
        Arc::new(IssueNoteGate {
            outbox: self.outbox.clone(),
        })
    }

    pub(super) fn attach(
        self: &Arc<Self>,
        service: ConversationService,
        scheduler: &dyn nessa_deployment::application::Scheduler,
    ) {
        if self.conversations.set(service.clone()).is_err() {
            return;
        }
        let relay = self.clone();
        scheduler.keep("issue_notes", each_run(relay, Self::run));
    }

    fn now(&self) -> i64 {
        (self.clock)()
    }

    async fn run(self: Arc<Self>) {
        self.sweep_dead_leads().await;
        let mut swept = nessa_timer::clock::now();
        loop {
            let busy = self.pass().await >= BATCH;
            if nessa_timer::clock::now() - swept >= SWEEP_EVERY {
                self.sweep_left().await;
                swept = nessa_timer::clock::now();
            }
            if !busy {
                nessa_timer::clock::sleep(POLL).await;
            }
        }
    }

    pub(super) async fn pass(&self) -> usize {
        let Ok(rows) = self.outbox.due(self.now(), BATCH).await else {
            return 0;
        };
        let taken = rows.len();
        for row in rows {
            let handled = contained(async {
                match row.state {
                    OutboxState::Owed => self.leave(&row).await,
                    OutboxState::Dead => self.end_dead(&row).await,
                    OutboxState::Recall => self.recall(&row).await,
                    OutboxState::Left => {}
                }
            });
            if let Err(crash) = handled.await {
                tracing::error!(%crash, entry = row.entry.as_str(), "an issue's note crashed; it is done later");
                let now = self.now();
                let later = now + backoff(row.attempts);
                let _ = self.outbox.defer(row.entry.clone(), later, now).await;
            }
        }
        taken
    }

    fn conversation(&self, thread: &ThreadId) -> Option<(ConversationService, ConversationId)> {
        let service = self.conversations.get()?.clone();
        let id = ConversationId::new(thread.as_str()).ok()?;
        Some((service, id))
    }

    async fn leave(&self, row: &OutboxRow) {
        let Some((service, id)) = self.conversation(&row.thread) else {
            return;
        };
        let mark = IssueMark::of(row);
        let (Some(host_mark), Ok(actor)) = (
            mark.mark(),
            ActionContext::new(
                row.actor_principal.as_str(),
                &row.actor_surface,
                format!("{REQUEST_PREFIX}{}", mark.key()),
            ),
        ) else {
            let _ = self
                .outbox
                .settle(row.entry.clone(), row.assignment, OutboxState::Owed)
                .await;
            return;
        };
        if !matches!(
            self.outbox
                .mark_tried(row.entry.clone(), row.assignment)
                .await,
            Ok(true)
        ) {
            return;
        }
        let now = self.now();
        let left: Result<(NoteRecord, NoteState), HostNoteError> = service
            .leave_host_note(id, access(row, &mark), actor, host_mark, note_text(row))
            .await;
        match settled(&left) {
            Settled::Left => {
                let _ = self
                    .outbox
                    .mark_left(row.entry.clone(), row.assignment, now)
                    .await;
            }
            Settled::Dead => {
                let _ = self
                    .outbox
                    .mark_dead(row.entry.clone(), row.assignment, now)
                    .await;
            }
            Settled::Owed => {
                let _ = self
                    .outbox
                    .settle(row.entry.clone(), row.assignment, OutboxState::Owed)
                    .await;
            }
            Settled::Later => {
                let _ = self
                    .outbox
                    .defer(row.entry.clone(), now + backoff(row.attempts), now)
                    .await;
            }
        }
    }

    async fn end_dead(&self, row: &OutboxRow) {
        let ended = self
            .issues
            .end_dead_lead(row.owner.clone(), row.issue.clone(), row.assignment)
            .await;
        if ended.is_err() {
            let now = self.now();
            let _ = self
                .outbox
                .defer(row.entry.clone(), now + backoff(row.attempts), now)
                .await;
        }
    }

    async fn recall(&self, row: &OutboxRow) {
        let mark = IssueMark::of(row);
        let withdrawn = match (self.conversation(&row.thread), mark.mark()) {
            (Some((service, id)), Some(host_mark)) => {
                service
                    .withdraw_host_note(id, access(row, &mark), host_mark)
                    .await
            }
            _ => Ok(NoteWithdrawal::Missing),
        };
        let now = self.now();
        match withdrawn {
            Ok(NoteWithdrawal::Taken(_))
            | Ok(NoteWithdrawal::Retired(NoteRetirementReason::Expired)) => {
                let _ = self
                    .outbox
                    .settle(row.entry.clone(), row.assignment, OutboxState::Recall)
                    .await;
            }
            Err(ConversationError::Deleted | ConversationError::NotFound) if row.tried => {
                let _ = self
                    .outbox
                    .settle(row.entry.clone(), row.assignment, OutboxState::Recall)
                    .await;
            }
            Ok(NoteWithdrawal::Withdrawn)
            | Ok(NoteWithdrawal::Missing)
            | Ok(NoteWithdrawal::Retired(_))
            | Err(ConversationError::Deleted | ConversationError::NotFound) => {
                let _ = self.outbox.reowe(row.entry.clone(), now).await;
            }
            Err(_) => {
                let _ = self
                    .outbox
                    .defer(row.entry.clone(), now + backoff(row.attempts), now)
                    .await;
            }
        }
    }

    pub(super) async fn sweep_left(&self) {
        let before = self.now() - SWEEP_AFTER_MS;
        let Ok(rows) = self.outbox.left_before(before, 64).await else {
            return;
        };
        for row in rows {
            let Some((service, id)) = self.conversation(&row.thread) else {
                continue;
            };
            let mark = IssueMark::of(&row);
            let Some(host_mark) = mark.mark() else {
                continue;
            };
            let now = self.now();
            match service
                .host_note_state(id.clone(), access(&row, &mark), host_mark.clone())
                .await
            {
                Ok(Some(NoteState::Retired(retirement)))
                    if retirement.reason == NoteRetirementReason::Withdrawn => {}
                Ok(Some(NoteState::Assigned(_) | NoteState::Retired(_))) => {
                    let _ = self
                        .outbox
                        .settle(row.entry.clone(), row.assignment, OutboxState::Left)
                        .await;
                }
                Ok(Some(NoteState::Pending)) if now - row.updated_at >= EXPIRED_AFTER_MS => {
                    match service
                        .withdraw_host_note(id, access(&row, &mark), host_mark)
                        .await
                    {
                        Ok(NoteWithdrawal::Retired(NoteRetirementReason::Withdrawn)) => {}
                        Ok(NoteWithdrawal::Taken(_) | NoteWithdrawal::Retired(_)) => {
                            let _ = self
                                .outbox
                                .settle(row.entry.clone(), row.assignment, OutboxState::Left)
                                .await;
                        }
                        Ok(NoteWithdrawal::Withdrawn | NoteWithdrawal::Missing) => {
                            let _ = self
                                .outbox
                                .reopen(row.entry.clone(), row.assignment, now)
                                .await;
                        }
                        Err(_) => {}
                    }
                }
                Ok(Some(NoteState::Pending)) => {}
                Ok(Some(NoteState::Recorded) | None) => {
                    let _ = self
                        .outbox
                        .reopen(row.entry.clone(), row.assignment, now)
                        .await;
                }
                Err(ConversationError::Deleted | ConversationError::NotFound) => {
                    let _ = self
                        .outbox
                        .mark_dead(row.entry.clone(), row.assignment, now)
                        .await;
                }
                Err(_) => {}
            }
        }
    }

    async fn sweep_dead_leads(&self) {
        let Some(service) = self.conversations.get() else {
            return;
        };
        let mut after = AssignmentId(0);
        loop {
            let Ok(leads) = self.outbox.open_leads(after, 256).await else {
                return;
            };
            let Some(last) = leads.last() else {
                return;
            };
            after = last.assignment;
            for lead in &leads {
                let Ok(id) = ConversationId::new(lead.thread.as_str()) else {
                    continue;
                };
                let gone = match owner_caller(&lead.owner) {
                    Some(caller) => service.conversation_gone(id, caller).await,
                    None => service.left_owner(&id, &lead.owner).await,
                };
                if let Ok(true) = gone {
                    let _ = self
                        .issues
                        .end_dead_lead(lead.owner.clone(), lead.issue.clone(), lead.assignment)
                        .await;
                }
            }
        }
    }
}

fn owner_caller(owner: &Owner) -> Option<ConversationCaller> {
    Some(ConversationCaller {
        organization_id: owner.organization().clone(),
        principal_id: match owner.subject() {
            OwnerRef::Person(principal) => principal.clone(),
            OwnerRef::Group(_) => return None,
        },
        surface_id: ISSUES_SURFACE.into(),
        action_id: "issnote-sweep".into(),
        person: None,
    })
}

#[derive(Debug, PartialEq, Eq)]
enum Settled {
    Left,
    Dead,
    Owed,
    Later,
}

fn settled<T>(left: &Result<T, HostNoteError>) -> Settled {
    match left {
        Ok(_) => Settled::Left,
        Err(HostNoteError::Conversation(
            ConversationError::Deleted | ConversationError::NotFound,
        )) => Settled::Dead,
        Err(HostNoteError::Full) => Settled::Owed,
        Err(HostNoteError::Busy | HostNoteError::RateLimited | HostNoteError::Conversation(_)) => {
            Settled::Later
        }
    }
}

fn backoff(attempts: u32) -> i64 {
    RATE_BACKOFF_MS
        .saturating_mul(1_i64 << attempts.min(16))
        .min(MAX_BACKOFF_MS)
}

pub(super) struct IssueNoteGate {
    outbox: Arc<dyn NoteOutbox>,
}

impl HostNoteGate for IssueNoteGate {
    fn check<'a>(
        &'a self,
        conversation: &'a ConversationId,
        marks: &'a [HostMark],
    ) -> ConversationFuture<'a, HostNoteVerdicts> {
        Box::pin(async move {
            let mut verdicts = HostNoteVerdicts::default();
            let Ok(thread) = ThreadId::new(&conversation.to_string()) else {
                return Ok(verdicts);
            };
            for mark in marks {
                let Some(parsed) = IssueMark::parse(mark) else {
                    continue;
                };
                match self
                    .outbox
                    .lead_open(parsed.assignment, thread.clone())
                    .await
                {
                    Ok(true) => verdicts.allowed.push(mark.clone()),
                    Ok(false) => verdicts.withdrawn.push(mark.clone()),
                    Err(_) => {}
                }
            }
            Ok(verdicts)
        })
    }
}

#[cfg(test)]
#[path = "../../tests/composition/issue_notes.rs"]
mod tests;
