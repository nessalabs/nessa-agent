use super::super::records::SelectionHeld;
use super::super::{
    load_conversation, provider_approval_mode, ConversationService, LiveConversation,
};
use crate::application::{ConversationCaller, ConversationError, RevisionHold, UnfinishedTurns};
use crate::timer::clock;
use futures_util::{stream, StreamExt};
use nessa_agent_domain::agent_execution::executions::Initiator;
use nessa_agent_engine::handles::{Owed, Phase, RecoveryError, Resume};
use nessa_agent_ports::agent_execution::{permissions::ActionContext, providers::ApprovalMode};
use nessa_conversation_core::ConversationId;
use nessa_session_view::domain::ConversationApprovalMode;
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FailureRetry {
    pub at_ms: Option<u64>,
}

#[derive(Default)]
pub(in crate::application::service) struct LoadedMarks {
    due: Vec<ConversationId>,
    count: usize,
}
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FailureBackoff {
    pub first: Duration,
    pub most: Duration,
    pub attempts: u32,
}
impl Default for FailureBackoff {
    fn default() -> Self {
        Self {
            first: Duration::from_secs(5),
            most: Duration::from_secs(300),
            attempts: 24,
        }
    }
}
impl FailureBackoff {
    pub fn delay(&self, failures: u32) -> Duration {
        let doublings = failures.saturating_sub(1).min(31);
        self.first.saturating_mul(1 << doublings).min(self.most)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::application::service) struct Retry {
    failures: u32,
    at_ms: Option<u64>,
    left: bool,
}

impl Retry {
    pub(in crate::application::service) fn leave(&mut self) {
        self.left = true;
    }
}

enum Resuming {
    Decided,
    Blocked(std::sync::Weak<LiveConversation>),
}

enum Decision {
    Resume(Option<RevisionHold>),
    Decline,
    Unknown,
}

async fn non_default_mode(live: &LiveConversation) -> bool {
    live.projection
        .lock()
        .await
        .view()
        .selection
        .as_ref()
        .is_some_and(|selection| selection.approval_mode != ConversationApprovalMode::Ask)
}

async fn model_change_left_pending(service: &ConversationService, id: &ConversationId) -> bool {
    matches!(
        service.inner.metadata.pending_model_change(id).await,
        Ok(Some(_))
    )
}

pub(in crate::application::service) async fn stuck(live: &LiveConversation) -> bool {
    live.agent.state().phase() == Phase::NeedsClose || mode_lost(live).await
}

pub(in crate::application::service) async fn mode_lost(live: &LiveConversation) -> bool {
    committed_mode(live)
        .await
        .is_some_and(|mode| live.agent.settings().approval_mode() != Some(mode))
}

pub(in crate::application::service) async fn committed_mode(
    live: &LiveConversation,
) -> Option<ApprovalMode> {
    live.projection
        .lock()
        .await
        .view()
        .selection
        .as_ref()
        .map(|selection| provider_approval_mode(selection.approval_mode))
}

const RESUME_CONCURRENCY: usize = 32;

impl ConversationService {
    pub(in crate::application::service) async fn owes_turns(
        &self,
        id: &ConversationId,
    ) -> Result<bool, ConversationError> {
        let Some(marks) = self.inner.sending.unfinished_turns.get() else {
            return Ok(false);
        };
        Ok(marks
            .marked()
            .await?
            .iter()
            .any(|mark| mark.conversation_id == *id))
    }

    pub fn bind_unfinished_turns(&self, marks: Arc<dyn UnfinishedTurns>, backoff: FailureBackoff) {
        assert!(
            self.inner.sending.unfinished_turns.set(marks).is_ok(),
            "unfinished_turns wired once"
        );
        assert!(
            self.inner.sending.failure_backoff.set(backoff).is_ok(),
            "failure_backoff wired once"
        );
    }

    pub async fn resume_unfinished(&self) -> Result<usize, ConversationError> {
        if self.inner.sending.unfinished_turns.get().is_none() {
            return Ok(0);
        }
        let loaded = self.load_unfinished_marks().await?;
        let (due, count) = (loaded.due.clone(), loaded.count);
        self.inner.sending.retry_scheduled.notify_one();
        stream::iter(due)
            .for_each_concurrent(RESUME_CONCURRENCY, |id| async move {
                if self.inner.retirement.get().is_some() {
                    return;
                }
                self.resume_or_retry(&id).await;
            })
            .await;
        Ok(count)
    }

    pub(in crate::application::service) async fn load_unfinished_marks(
        &self,
    ) -> Result<&LoadedMarks, ConversationError> {
        self.inner
            .sending
            .loaded_marks
            .get_or_try_init(|| async {
                let Some(marks) = self.inner.sending.unfinished_turns.get() else {
                    return Ok(LoadedMarks::default());
                };
                let marked = marks.marked().await?;
                let count = marked.len();
                let now = self.inner.clock.unix_milliseconds();
                let mut due = Vec::with_capacity(count);
                for mark in marked {
                    let waiting = mark.retry_at_ms.filter(|at| *at > now);
                    self.inner.records.with(&mark.conversation_id, |kept| {
                        kept.unfinished = Some(Retry {
                            failures: mark.failures,
                            at_ms: waiting,
                            left: false,
                        });
                    });
                    if waiting.is_none() {
                        due.push(mark.conversation_id);
                    }
                }
                Ok(LoadedMarks { due, count })
            })
            .await
    }

    async fn resume_or_retry(&self, id: &ConversationId) {
        let blocked = match self.resume_conversation(id).await {
            Ok(Resuming::Decided) => return,
            Ok(Resuming::Blocked(live)) => Some(live),
            Err(error) => {
                tracing::warn!(conversation_id = %id, %error, "unfinished turns could not be resumed; retrying after a backoff");
                None
            }
        };
        let spent = self
            .inner
            .sending
            .failure_backoff
            .get()
            .is_some_and(|backoff| {
                self.marked(id)
                    .is_some_and(|retry| retry.failures >= backoff.attempts)
            });
        if spent {
            tracing::warn!(conversation_id = %id, "a conversation that cannot take its retry is left to its next opening");
            self.inner.records.with(id, |kept| {
                if let Some(retry) = kept.unfinished.as_mut() {
                    retry.leave();
                }
            });
            self.inner.live_changes.publish(id);
        }
        if spent || self.inner.retirement.get().is_some() || self.marked(id).is_none() {
            return;
        }
        let mut failed = true;
        if let Some(waiting) = blocked {
            let _submissions = self.inner.records.mode_changes().lock(id).await;
            if let Some(live) = waiting.upgrade() {
                if stuck(&live).await {
                    if live.agent.state().unfinished().is_empty() {
                        self.release_for_reopen(id, live).await;
                    }
                } else {
                    failed = live.agent.state().phase() != Phase::Starting;
                }
            }
        }
        self.schedule_retry(id, failed).await;
    }

    async fn resume_conversation(
        &self,
        id: &ConversationId,
    ) -> Result<Resuming, ConversationError> {
        let Some(record) = load_conversation(self.inner.metadata.as_ref(), id).await? else {
            return self.drop_mark(id).await.map(|()| Resuming::Decided);
        };
        if record.deletion().is_some() {
            return self.drop_mark(id).await.map(|()| Resuming::Decided);
        }
        let caller = ConversationCaller::owner_of(
            &record,
            "gateway",
            format!("resume_owed:{}", Uuid::new_v4()),
        )?;
        let live = self.resolve(id, &caller).await?;
        let opened = Arc::downgrade(&live);
        Ok(if self.resume_owed(id, live).await {
            Resuming::Decided
        } else {
            Resuming::Blocked(opened)
        })
    }

    pub(in crate::application::service) async fn save_known_endings(
        &self,
        id: &ConversationId,
        live: &LiveConversation,
    ) {
        let _ = live.join_attachment_owner().await;
        match live.agent.recovery().settle().await {
            Ok(()) => self.turns_ended(id),
            Err(error) => {
                tracing::warn!(conversation_id = %id, %error, "a finished turn's ending could not be saved; it is saved with the retained history");
            }
        }
    }

    pub(in crate::application::service) async fn resume_owed(
        &self,
        id: &ConversationId,
        live: Arc<LiveConversation>,
    ) -> bool {
        self.save_known_endings(id, &live).await;
        if self.inner.sending.unfinished_turns.get().is_none() || self.marked(id).is_none() {
            return false;
        }
        if matches!(
            live.agent.state().phase(),
            Phase::NeedsClose | Phase::Starting
        ) {
            return false;
        }
        let waiting = Arc::downgrade(&live);
        drop(live);
        let _threads = self.thread_admission(id).await;
        let Ok(_admission) = self.admit().await else {
            return false;
        };
        let _submissions = self.inner.records.mode_changes().lock(id).await;
        let Some(live) = waiting.upgrade() else {
            return false;
        };
        if !self.holds_open(id, &live).await || stuck(&live).await {
            if model_change_left_pending(self, id).await {
                drop(live);
                self.recover_model_for_resumption(SelectionHeld::of_guard(&_submissions), id)
                    .await;
            }
            return false;
        }
        if model_change_left_pending(self, id).await {
            drop(live);
            self.recover_model_for_resumption(SelectionHeld::of_guard(&_submissions), id)
                .await;
            return false;
        }
        if !matches!(self.inner.metadata.pending_mode_change(id).await, Ok(None))
            || !matches!(self.inner.metadata.pending_model_change(id).await, Ok(None))
        {
            return false;
        }
        if let Err(error) = live.agent.session().save_retained_lease_records().await {
            tracing::warn!(conversation_id = %id, %error, "retained recovery history could not be saved");
            return false;
        }
        self.turns_ended(id);
        let Ok(actor) = ActionContext::new("gateway", "resume_owed", Uuid::new_v4().to_string())
        else {
            return false;
        };
        let non_default_mode = non_default_mode(&live).await;
        let required_mode = match self.inner.metadata.requires_mode_verification(id).await {
            Ok(verify) if non_default_mode || verify => committed_mode(&live).await,
            Ok(_) => None,
            Err(_) => return false,
        };
        let mut resumed = Vec::new();
        let mut unsettled = false;
        let Ok(Some(owner)) = load_conversation(self.inner.metadata.as_ref(), id).await else {
            return false;
        };
        let recovery = live.agent.acting_as(actor.into()).recovery();
        for owed in recovery.list().await {
            let Ok(stop_caller) = ConversationCaller::owner_of(&owner, "gateway", "resume_owed")
            else {
                return false;
            };
            match self.captured_stop_actor(id, owed.run(), &stop_caller).await {
                Ok(Some(_)) => {
                    unsettled = true;
                    continue;
                }
                Ok(None) => {}
                Err(error) => {
                    tracing::warn!(conversation_id = %id, %error, "captured Stop selection cannot be checked");
                    unsettled = true;
                    continue;
                }
            }
            let held = match self
                .resume_decision(&live, id, &owed, non_default_mode)
                .await
            {
                Decision::Resume(held) => held,
                Decision::Decline => {
                    if let Err(error) = recovery.decline(owed.id()).await {
                        unsettled = true;
                        tracing::warn!(conversation_id = %id, execution_id = %owed.run(), %error, "a declined turn could not be recorded; the next opening tries again");
                    }
                    self.turns_ended(id);
                    continue;
                }
                Decision::Unknown => {
                    unsettled = true;
                    continue;
                }
            };
            let mut resume = Resume::new(owed.id());
            if let Some(mode) = required_mode {
                resume = resume.approval_mode(mode);
            }
            match recovery.resume(resume).await {
                Ok(turn) => resumed.push(turn),
                Err(RecoveryError::Unrecorded {
                    turn: Some(turn),
                    missing,
                }) => {
                    tracing::error!(conversation_id = %id, execution_id = %owed.run(), %missing, "a resumed turn's record could not be saved");
                    resumed.push(turn);
                }
                Err(RecoveryError::Exhausted) => tracing::warn!(
                    conversation_id = %id,
                    execution_id = %owed.run(),
                    "a turn with no resumes left is left ended"
                ),
                Err(RecoveryError::NotOwed) => self.turns_ended(id),
                Err(error) => {
                    unsettled = true;
                    tracing::warn!(
                        conversation_id = %id,
                        execution_id = %owed.run(),
                        %error,
                        "an unfinished turn could not be resumed; the next opening tries again"
                    );
                }
            }
            drop(held);
        }
        if !unsettled {
            if let Err(error) = self.clear_if_nothing_owed(id, &live).await {
                unsettled = true;
                tracing::warn!(conversation_id = %id, %error, "a finished conversation's mark could not be cleared");
            }
        }
        drop(_submissions);
        drop(_threads);
        self.turns_ended(id);
        for turn in resumed {
            self.watch_turn(id, live.clone(), turn, true).await;
        }
        !unsettled
    }

    async fn resume_decision(
        &self,
        live: &LiveConversation,
        id: &ConversationId,
        owed: &Owed,
        non_default_mode: bool,
    ) -> Decision {
        let ended_by_host = live
            .agent
            .session()
            .snapshot()
            .await
            .is_some_and(|snapshot| {
                snapshot
                    .turn_outcomes
                    .iter()
                    .any(|record| record.turn.as_str() == owed.run())
            });
        if ended_by_host {
            return Decision::Decline;
        }
        let grant = match owed.started_by().initiator() {
            Initiator::Owner | Initiator::Agent(_) => return Decision::Resume(None),
            Initiator::Shared(person) => {
                return match self
                    .admit_shared_turn(
                        live,
                        id,
                        person,
                        non_default_mode,
                        crate::application::RequestShape::default(),
                    )
                    .await
                {
                    Ok(()) => {
                        self.shared_turns_changed();
                        Decision::Resume(None)
                    }
                    Err(
                        ConversationError::Revoked
                        | ConversationError::DrivePolicyUnenforceable
                        | ConversationError::NotFound,
                    ) => Decision::Decline,
                    Err(_) => Decision::Unknown,
                };
            }
            Initiator::Grant(grant) => grant,
        };
        match self
            .check_drive_turn(live, id, grant, non_default_mode)
            .await
        {
            Ok(Err(_)) => return Decision::Decline,
            Err(_) => return Decision::Unknown,
            Ok(Ok(())) => {}
        }
        let Some(drive) = self.inner.drive.get() else {
            return Decision::Decline;
        };
        match drive
            .grants
            .hold_revision(id, grant.grant(), grant.policy_revision())
            .await
        {
            Ok(held) => Decision::Resume(Some(held)),
            Err(ConversationError::Revoked | ConversationError::DrivePolicyUnenforceable) => {
                Decision::Decline
            }
            Err(_) => Decision::Unknown,
        }
    }

    pub(in crate::application::service) async fn clear_if_nothing_owed(
        &self,
        id: &ConversationId,
        live: &LiveConversation,
    ) -> Result<(), ConversationError> {
        if self.inner.retirement.get().is_some()
            || !live.agent.state().unfinished().is_empty()
            || !live.agent.recovery().list().await.is_empty()
        {
            return Ok(());
        }
        live.agent.recovery().settle().await?;
        live.agent.session().save_retained_lease_records().await?;
        self.clear_mark(id).await
    }

    pub(in crate::application::service) async fn mark_unfinished(
        &self,
        id: &ConversationId,
    ) -> Result<(), ConversationError> {
        let Some(marks) = self.inner.sending.unfinished_turns.get() else {
            return Ok(());
        };
        if self.marked(id).is_some() {
            return Ok(());
        }
        marks.mark(id).await?;
        self.inner
            .records
            .with(id, |kept| kept.unfinished = Some(Retry::default()));
        Ok(())
    }

    pub(in crate::application::service) async fn after_settle(
        &self,
        id: &ConversationId,
        live: Arc<LiveConversation>,
    ) {
        self.consider_usage_limit(
            id,
            false,
            super::scheduled_messages::ScheduleActor::system(),
        )
        .await;
        let Some(live) = self.park_after_turn(id, live).await else {
            return;
        };
        if self.inner.sending.unfinished_turns.get().is_none()
            || self.inner.retirement.get().is_some()
            || self.marked(id).is_none()
        {
            return;
        }
        let waiting = Arc::downgrade(&live);
        drop(live);
        let _submissions = self.inner.records.mode_changes().lock(id).await;
        let Some(live) = waiting.upgrade() else {
            return;
        };
        if self.inner.retirement.get().is_some() || !live.agent.state().unfinished().is_empty() {
            return;
        }
        if live.agent.recovery().list().await.is_empty() {
            if let Err(error) = self.clear_if_nothing_owed(id, &live).await {
                tracing::warn!(conversation_id = %id, %error, "settled conversation history could not be acknowledged");
                self.schedule_retry(id, true).await;
            }
            return;
        }
        if stuck(&live).await {
            self.release_for_reopen(id, live).await;
        }
        self.schedule_retry(id, true).await;
    }

    pub(in crate::application::service) async fn settles(&self, live: &LiveConversation) -> bool {
        let deadline = clock::now() + self.inner.deletion_budgets.stop;
        loop {
            let state = live.agent.state();
            if state.unfinished().is_empty()
                || (state.running().is_none()
                    && !matches!(state.phase(), Phase::Ready | Phase::Starting)
                    && !state.may_hold_program())
            {
                return true;
            }
            if clock::now() >= deadline {
                return false;
            }
            clock::sleep(Duration::from_millis(10)).await;
        }
    }

    async fn holds_open(&self, id: &ConversationId, live: &Arc<LiveConversation>) -> bool {
        self.inner
            .conversations
            .lock()
            .await
            .get(id)
            .is_some_and(|slot| {
                !slot.stopping.load(std::sync::atomic::Ordering::SeqCst)
                    && matches!(slot.value.get(), Some(Ok(open)) if Arc::ptr_eq(open, live))
            })
    }

    async fn recover_model_for_resumption(&self, held: SelectionHeld<'_>, id: &ConversationId) {
        let Ok(Some(record)) = load_conversation(self.inner.metadata.as_ref(), id).await else {
            return;
        };
        let Ok(caller) = ConversationCaller::owner_of(
            &record,
            "gateway",
            format!("resume_selection:{}", Uuid::new_v4()),
        ) else {
            return;
        };
        let recovered = match self.recover_model_change(held, id, &caller).await {
            Ok(()) => self.recover_mode_change(id, &caller).await,
            Err(error) => Err(error),
        };
        match recovered {
            Ok(()) => {
                tracing::info!(conversation_id = %id, "a pending selection change was settled before resuming owed work")
            }
            Err(error) => {
                tracing::warn!(conversation_id = %id, %error, "a pending selection change could not be settled yet; the retry asks again")
            }
        }
    }

    async fn release_for_reopen(&self, id: &ConversationId, live: Arc<LiveConversation>) {
        let slot = self.inner.conversations.lock().await.get(id).cloned();
        let ours = slot.as_ref().is_some_and(
            |slot| matches!(slot.value.get(), Some(Ok(open)) if Arc::ptr_eq(open, &live)),
        );
        drop(live);
        if let (true, Some(slot)) = (ours, slot) {
            if !slot.stopping.load(std::sync::atomic::Ordering::SeqCst) {
                self.reopen_ended(id, slot, super::super::Reopen::Ended)
                    .await;
            }
        }
    }

    pub(in crate::application::service) async fn schedule_retry(
        &self,
        id: &ConversationId,
        failed: bool,
    ) {
        let (Some(marks), Some(backoff)) = (
            self.inner.sending.unfinished_turns.get(),
            self.inner.sending.failure_backoff.get(),
        ) else {
            return;
        };
        let failures = match self.marked(id) {
            None | Some(Retry { at_ms: Some(_), .. }) => return,
            Some(retry) => retry.failures.saturating_add(u32::from(failed)),
        };
        let delay = u64::try_from(backoff.delay(failures.max(1)).as_millis()).unwrap_or(u64::MAX);
        let at_ms = self.inner.clock.unix_milliseconds().saturating_add(delay);
        if let Err(error) = marks.defer(id, failures, at_ms).await {
            tracing::warn!(conversation_id = %id, %error, "a failed turn's retry could not be saved; it still runs, and a restart resumes it");
        }
        tracing::info!(conversation_id = %id, failures, delay_ms = delay, "work is still owed; retrying after a backoff");
        self.inner.records.with(id, |kept| {
            if let Some(retry) = kept.unfinished.as_mut() {
                *retry = Retry {
                    failures,
                    at_ms: Some(at_ms),
                    left: false,
                };
            }
        });
        self.inner.sending.retry_scheduled.notify_one();
        self.inner.live_changes.publish(id);
    }

    pub async fn run_failure_retries(&self) {
        loop {
            let scheduled = self.inner.sending.retry_scheduled.notified();
            tokio::pin!(scheduled);
            scheduled.as_mut().enable();
            if self.inner.retirement.get().is_some() {
                return;
            }
            let now = self.inner.clock.unix_milliseconds();
            let mut due = Vec::new();
            let mut next = None::<u64>;
            self.inner
                .records
                .each_unfinished(|id, retry| match retry.at_ms {
                    Some(at) if at <= now => {
                        retry.at_ms = None;
                        due.push(id.clone());
                    }
                    Some(at) => next = Some(next.map_or(at, |next| next.min(at))),
                    None => {}
                });
            stream::iter(due)
                .for_each_concurrent(RESUME_CONCURRENCY, |id| async move {
                    self.resume_or_retry(&id).await;
                })
                .await;
            let wait = next.map(|at| Duration::from_millis(at.saturating_sub(now)));
            tokio::select! {
                () = &mut scheduled => {}
                () = async {
                    match wait {
                        Some(wait) => clock::sleep(wait).await,
                        None => std::future::pending().await,
                    }
                } => {}
                () = self.retired() => return,
            }
        }
    }

    pub(in crate::application::service) async fn forget_unfinished(
        &self,
        id: &ConversationId,
    ) -> Result<(), ConversationError> {
        if self.marked(id).is_none() {
            return Ok(());
        }
        self.clear_mark(id).await
    }

    pub(in crate::application::service) async fn clear_mark(
        &self,
        id: &ConversationId,
    ) -> Result<(), ConversationError> {
        if self.inner.sending.unfinished_turns.get().is_none() {
            return Ok(());
        }
        self.drop_mark(id).await
    }

    pub(in crate::application::service) async fn drop_mark(
        &self,
        id: &ConversationId,
    ) -> Result<(), ConversationError> {
        let Some(marks) = self.inner.sending.unfinished_turns.get() else {
            return Ok(());
        };
        marks.clear(id).await?;
        self.inner.records.with(id, |kept| kept.unfinished = None);
        Ok(())
    }

    pub fn failure_retry(&self, id: &ConversationId) -> Option<FailureRetry> {
        self.inner.sending.failure_backoff.get()?;
        if self.inner.retirement.get().is_some() {
            return None;
        }
        self.marked(id)
            .filter(|retry| !retry.left)
            .map(|retry| FailureRetry { at_ms: retry.at_ms })
    }

    pub(in crate::application::service) fn marked(&self, id: &ConversationId) -> Option<Retry> {
        self.inner
            .records
            .read(id, |kept| kept.and_then(|kept| kept.unfinished))
    }
}
