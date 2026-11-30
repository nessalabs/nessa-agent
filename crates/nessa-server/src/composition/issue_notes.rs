//! A person's issue comment, carried to the issue's lead thread
//! (nessa-agent#1540): the relay between the issues store's outbox and the
//! lead's conversation, and the host note gate a turn's admission asks.
//!
//! ```text
//! owed   ──leave_host_note──▶ saved: left │ gone: dead │ full: ended │ rate: later
//! dead   ──end_dead_lead──▶ the store recalls the row
//! recall ──withdraw_host_note──▶ taken or expired: ended │ otherwise: owed to the new lead, or dropped
//! left, an hour on ──host_note_state──▶ taken or expired: ended │ gone: dead │ past its day: withdrawn
//! ```
//!
//! The store owns whom a comment is owed to; the conversation owns whether
//! a turn took the note; this relay owns nothing and only carries answers
//! between them. The conversation crate never calls the issues crate: it
//! asks this file's [`IssueNoteGate`] through its generic host note gate.
//!
//! The statechart is `docs/state/services/gateway/issue-agent-delivery.md`
//! (`IssueAgentDelivery.tla`).
use crate::conversation::application::{
    ConversationCaller, ConversationError, ConversationFuture, ConversationService, HostNoteError,
    HostNoteGate, HostNoteVerdicts,
};
use nessa_issues::application::{IssuesService, NoteOutbox, OutboxRow, OutboxState};
use nessa_issues::domain::{AssignmentId, EntryId, IssueId, Owner, ThreadId};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::permissions::ActionContext;
use nessa_sdk::application::agent_execution::sessions::{
    HostMark, NoteRecord, NoteRetirementReason, NoteState, NoteText, NoteWithdrawal,
};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

/// The kind every issue note's mark carries.
const MARK_KIND: &str = "issue";
/// The request a note's actor carries begins with this, then the mark's
/// key: one request per note, so the conversation's one-note-per-request
/// rule never joins two comments.
const REQUEST_PREFIX: &str = "issnote:";
/// How often the relay looks for due rows when nothing wakes it sooner.
const POLL: Duration = Duration::from_secs(1);
/// Most rows the relay takes in one pass, and so most conversations it
/// opens at once: leaving a note opens the agent.
const BATCH: usize = 8;
/// A `left` row is asked about once it is this old.
const SWEEP_AFTER_MS: i64 = 60 * 60 * 1000;
/// How often the sweep runs.
const SWEEP_EVERY: Duration = Duration::from_secs(60);
/// The first wait after an author's rate refused a note, doubled per try.
const RATE_BACKOFF_MS: i64 = 5_000;
const MAX_BACKOFF_MS: i64 = 5 * 60 * 1000;
/// A `left` row still pending this long after it was left is past the
/// note's lifetime, with a minute's room for the two clocks.
const EXPIRED_AFTER_MS: i64 = NoteRecord::PENDING_LIFETIME_MS as i64 + 60_000;
/// The note's own words, beside the comment.
const CUT_NOTE: &str = "\n\n[Cut. read_text {issueId, entryId} has all of it.]";

/// The parts of a mark's key: which issue, which comment, which lead.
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

/// The note's text, from values that never change, so leaving it again is
/// the same note: the issue's number and id, the comment's id, and the
/// comment cut to fit a note with a pointer to all of it.
pub(super) fn note_text(row: &OutboxRow) -> String {
    let head = format!(
        "Your person commented on issue #{} ({}, entry {}):\n\n",
        row.number.get(),
        row.issue.as_str(),
        row.entry.as_str()
    );
    let body = row.body.as_str();
    if head.len() + body.len() <= NoteText::MAX_BYTES {
        return format!("{head}{body}");
    }
    let mut cut = NoteText::MAX_BYTES - head.len() - CUT_NOTE.len();
    while !body.is_char_boundary(cut) {
        cut -= 1;
    }
    format!("{head}{}{CUT_NOTE}", &body[..cut])
}

/// The owner's caller for a row's conversation, acting under one request
/// per note.
fn access(row: &OutboxRow, mark: &IssueMark) -> ConversationCaller {
    ConversationCaller {
        organization_id: row.owner.organization().clone(),
        principal_id: row.owner.principal().clone(),
        surface_id: row.actor_surface.clone(),
        action_id: format!("{REQUEST_PREFIX}{}", mark.key()),
    }
}

/// The relay, and the gate the conversation asks.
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

    /// Bind the conversations, give them the gate, and start the relay on
    /// the current runtime. It runs as long as the runtime does.
    pub(super) fn attach(self: &Arc<Self>, service: ConversationService) {
        if self.conversations.set(service.clone()).is_err() {
            return;
        }
        service.bind_note_gate(Arc::new(IssueNoteGate {
            outbox: self.outbox.clone(),
        }));
        let relay = self.clone();
        tokio::spawn(async move { relay.run().await });
    }

    fn now(&self) -> i64 {
        (self.clock)()
    }

    async fn run(self: Arc<Self>) {
        self.sweep_dead_leads().await;
        let mut swept = nessa_timer::clock::now();
        loop {
            // A full batch means more may be due: go again at once.
            let busy = self.pass().await >= BATCH;
            if swept.elapsed() >= SWEEP_EVERY {
                self.sweep_left().await;
                swept = nessa_timer::clock::now();
            }
            if !busy {
                nessa_timer::clock::sleep(POLL).await;
            }
        }
    }

    /// One pass over the due rows; answers how many it took.
    pub(super) async fn pass(&self) -> usize {
        let Ok(rows) = self.outbox.due(self.now(), BATCH).await else {
            return 0;
        };
        let taken = rows.len();
        for row in rows {
            match row.state {
                OutboxState::Owed => self.leave(&row).await,
                OutboxState::Dead => self.end_dead(&row).await,
                OutboxState::Recall => self.recall(&row).await,
                OutboxState::Left => {}
            }
        }
        taken
    }

    fn conversation(&self, thread: &ThreadId) -> Option<(ConversationService, ConversationId)> {
        let service = self.conversations.get()?.clone();
        let id = ConversationId::new(thread.as_str()).ok()?;
        Some((service, id))
    }

    /// `owed`: leave the note, then mark the row left, only while it is
    /// still owed to that assignment.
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
            // A row whose values cannot make a note never will.
            let _ = self
                .outbox
                .settle(row.entry.clone(), row.assignment, OutboxState::Owed)
                .await;
            return;
        };
        // From here the note may be in that conversation, and a deleted
        // conversation's records no longer say whether a turn took it.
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
        match left {
            Ok(_) => {
                let _ = self
                    .outbox
                    .mark_left(row.entry.clone(), row.assignment, now)
                    .await;
            }
            Err(HostNoteError::Conversation(
                ConversationError::Deleted | ConversationError::NotFound,
            )) => {
                let _ = self
                    .outbox
                    .mark_dead(row.entry.clone(), row.assignment, now)
                    .await;
            }
            // 1024 notes for the conversation's life: this one never fits.
            Err(HostNoteError::Full) => {
                let _ = self
                    .outbox
                    .settle(row.entry.clone(), row.assignment, OutboxState::Owed)
                    .await;
            }
            Err(HostNoteError::RateLimited) => {
                let _ = self
                    .outbox
                    .defer(row.entry.clone(), now + backoff(row.attempts), now)
                    .await;
            }
            // Anything else is tried again later, keeping the row's place.
            Err(HostNoteError::Conversation(_)) => {
                let _ = self
                    .outbox
                    .defer(row.entry.clone(), now + backoff(row.attempts), now)
                    .await;
            }
        }
    }

    /// `dead`: end the lead whose conversation is gone, guarded by its
    /// assignment; the store recalls the row in the same transaction.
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

    /// `recall`: settle the note with the old conversation, then move the
    /// row on, or end it.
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
            // Taken once, by the lead it was left for; or expired, and an
            // expired comment is never owed again.
            Ok(NoteWithdrawal::Taken(_))
            | Ok(NoteWithdrawal::Retired(NoteRetirementReason::Expired)) => {
                let _ = self
                    .outbox
                    .settle(row.entry.clone(), row.assignment, OutboxState::Recall)
                    .await;
            }
            // Gone after a note may have been left: its records, which
            // alone said whether a turn took it, are erased. Owing it again
            // could hand it to a second turn, so it ends here; the comment
            // stays in the issue's timeline.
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

    /// `left` rows an hour old: ask where the note stands. A note a turn
    /// took or that expired ends the row; a gone conversation makes it dead;
    /// a note still waiting past its day is withdrawn, which retires it as
    /// expired.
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
                // Withdrawn by the gate: the lead it was left for is no
                // longer open, so the row is (or is about to be) recalled,
                // and the recall owes it on.
                Ok(Some(NoteState::Retired(retirement)))
                    if retirement.reason == NoteRetirementReason::Withdrawn => {}
                // Each end below holds only while the row is still left to
                // that lead: a hand-off that recalled it meanwhile stands.
                Ok(Some(NoteState::Assigned(_) | NoteState::Retired(_))) => {
                    let _ = self
                        .outbox
                        .settle(row.entry.clone(), row.assignment, OutboxState::Left)
                        .await;
                }
                // Still waiting a day after it was left: its lifetime is
                // over, so asking it back retires it as expired.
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
                        // Accepted later than the row says: leave it again.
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
                // Not in the records after all: leave it again, to the same lead.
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

    /// At startup: end every open lead whose conversation is gone, so a
    /// deletion while the gateway was down still frees the issue.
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
                let caller = owner_caller(&lead.owner);
                if let Ok(true) = service.conversation_gone(id, caller).await {
                    let _ = self
                        .issues
                        .end_dead_lead(lead.owner.clone(), lead.issue.clone(), lead.assignment)
                        .await;
                }
            }
        }
    }
}

fn owner_caller(owner: &Owner) -> ConversationCaller {
    ConversationCaller {
        organization_id: owner.organization().clone(),
        principal_id: owner.principal().clone(),
        surface_id: "nessa-issues".into(),
        action_id: "issnote-sweep".into(),
    }
}

fn backoff(attempts: u32) -> i64 {
    RATE_BACKOFF_MS
        .saturating_mul(1_i64 << attempts.min(16))
        .min(MAX_BACKOFF_MS)
}

/// The host note gate for issue notes: a marked note may be taken while its
/// assignment is still the open lead, held by this conversation's thread.
/// A note whose lead ended is withdrawn. A store that cannot answer leaves
/// every note waiting.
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
                    // Not an issue note: another feature's, which this gate
                    // has no word on.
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
