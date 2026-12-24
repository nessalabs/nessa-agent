//! Turns a restart left unfinished are carried on when the gateway starts
//! (issue #970).
//!
//! ```text
//! submission ──▶ mark the conversation (durable) ──▶ agent takes the turn
//! last receipt settles, agent idle, not retiring ──▶ clear the mark
//! retirement, mode recovery ──▶ Agent::suspend: what was queued or running
//!   is saved as owed
//! start ──▶ resume_unfinished: every marked conversation, a few at a time
//!   ──▶ opened as its owner ──▶ attached ──▶ resume_owed
//! any opening of a marked conversation ──▶ resume_owed
//! a turn settles, agent idle, history owes work (a failure a retry can fix)
//!   ──▶ defer the mark: failures + 1, retry due after FailureBackoff
//!   ──▶ an agent that awaits its close is closed (its work stays owed)
//!   ──▶ run_failure_retries, at the due time ──▶ opened ──▶ resume_owed
//! a resume that cannot run now (not opened, its attachment failed)
//!   ──▶ retried after the backoff; an agent stuck that way is closed first
//! resume_owed, under the submission lock:
//!   for each Agent::owed_turns
//!     a share grant's turn whose grant no longer admits it
//!       ──▶ Agent::decline_turn (NotResumed, audited Declined)
//!     ──▶ Agent::resume_turn ──▶ the successor is watched like a submission
//!   nothing left to do ──▶ clear the mark
//! ```
//!
//! The mark only says where to look ([`UnfinishedTurns`]); the conversation's
//! history decides what is owed. A mark left behind costs one opening that
//! finds nothing; a mark missing loses a turn, so it is written before the
//! agent is asked.
use super::super::records::SelectionHeld;
use super::super::{
    load_conversation, provider_approval_mode, ConversationService, LiveConversation,
};
use crate::application::{ConversationCaller, ConversationError, RevisionHold, UnfinishedTurns};
use crate::timer::clock;
use futures_util::{stream, StreamExt};
use nessa_agent_domain::agent_execution::executions::Initiator;
use nessa_agent_engine::agent_execution::agents::{OwedTurn, Resumed};
use nessa_agent_ports::agent_execution::{
    agents::AttachmentPhase, permissions::ActionContext, providers::ApprovalMode,
};
use nessa_conversation_core::ConversationId;
use nessa_session_view::domain::ConversationApprovalMode;
use std::sync::Arc;
use std::time::Duration;

/// A retry the loop will send ([`ConversationService::failure_retry`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FailureRetry {
    /// When it is due, in Unix milliseconds; `None` while it is not yet
    /// scheduled or is being sent now.
    pub at_ms: Option<u64>,
}

/// The marks read once after a start ([`ConversationService::load_unfinished_marks`]).
#[derive(Default)]
pub(in crate::application::service) struct LoadedMarks {
    /// Those to resume at once: none waits for a failure retry.
    due: Vec<ConversationId>,
    /// How many there were.
    count: usize,
}
use uuid::Uuid;

/// How long a failure's retry waits: `first` after the first failure in a
/// row, twice as long after each next one, never longer than `most`. A turn
/// gets at most `Resumption::MAX_RESUMES` successors, so a failure that
/// repeats as the turn runs ends. A conversation that cannot be opened or
/// take a turn at all is tried `attempts` times in a row, then left to its
/// next opening or the next start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FailureBackoff {
    /// The wait after the first failure in a row.
    pub first: Duration,
    /// The longest wait.
    pub most: Duration,
    /// Retries in a row before a conversation that cannot take a turn is
    /// left to its next opening.
    pub attempts: u32,
}
impl Default for FailureBackoff {
    fn default() -> Self {
        // About an hour and a half of trying before it waits for an opening.
        Self {
            first: Duration::from_secs(5),
            most: Duration::from_secs(300),
            attempts: 24,
        }
    }
}
impl FailureBackoff {
    /// The wait before the `failures`th retry in a row (counting from one).
    pub fn delay(&self, failures: u32) -> Duration {
        let doublings = failures.saturating_sub(1).min(31);
        self.first.saturating_mul(1 << doublings).min(self.most)
    }
}

/// What this run knows of one marked conversation's failure retries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::application::service) struct Retry {
    /// Failure retries in a row so far.
    failures: u32,
    /// When the next is due, in Unix milliseconds; `None` when none waits.
    at_ms: Option<u64>,
    /// The loop gave up after `attempts` in a row: the work is left to the
    /// conversation's next opening, and no try follows by itself.
    left: bool,
}

impl Retry {
    /// The loop gives up: the work waits for the conversation's next opening.
    pub(in crate::application::service) fn leave(&mut self) {
        self.left = true;
    }
}

/// What [`ConversationService::resume_conversation`] could do.
enum Resuming {
    /// Every owed turn was decided, or there was nothing to decide.
    Decided,
    /// Nothing could be decided now, for the agent this opening holds.
    Blocked(std::sync::Weak<LiveConversation>),
}

/// What [`ConversationService::resume_decision`] made of one owed turn.
enum Decision {
    /// Resume it, holding this grant revision across the resume, if any.
    Resume(Option<RevisionHold>),
    /// Leave it ended: its grant no longer admits it.
    Decline,
    /// Not decidable now: leave it owed, and the mark set.
    Unknown,
}

/// Whether `live` runs in an approval mode other than Ask, which no share
/// grant's turn is admitted in.
async fn non_default_mode(live: &LiveConversation) -> bool {
    live.projection
        .lock()
        .await
        .view()
        .selection
        .as_ref()
        .is_some_and(|selection| selection.approval_mode != ConversationApprovalMode::Ask)
}

/// Whether `live`'s agent cannot take a turn until it is closed and opened
/// again: it awaits its close, its attachment failed, or it lost the
/// conversation's approval mode with its attachment ([`mode_lost`]).
/// Whether `id` has a model change still pending. Asked under the
/// conversation's submission lock, which `change_model` holds until its
/// change is settled or left uncertain: one pending here is a change whose
/// caller is gone, which nothing but its recovery settles. A mode change is
/// different: one asked while a turn runs is held, pending, until that turn
/// ends, and settles then on its own.
async fn model_change_left_pending(service: &ConversationService, id: &ConversationId) -> bool {
    matches!(
        service.inner.metadata.pending_model_change(id).await,
        Ok(Some(_))
    )
}

pub(in crate::application::service) async fn stuck(live: &LiveConversation) -> bool {
    live.agent.awaits_close()
        || matches!(
            live.agent.attachment_status().phase(),
            AttachmentPhase::Failed(_)
        )
        || mode_lost(live).await
}

/// Whether `live`'s agent would open its next attachment at an approval
/// mode other than the conversation's. A mode changed live is held by the
/// attachment it was applied on, and by one the agent recovers by itself;
/// once a failure leaves the agent for its owner to attach again, the next
/// attachment opens at the mode the agent was opened with
/// (`Agent::approval_mode`). A turn must never run so: the agent is closed
/// and the conversation opened again, at its record's mode.
///
/// Asked under the conversation's submission lock, which a mode change holds
/// until both the agent and the record have it: a diverged mode in any
/// phase, an attachment opened again at the agent's first mode among them,
/// is then a lost one.
pub(in crate::application::service) async fn mode_lost(live: &LiveConversation) -> bool {
    committed_mode(live)
        .await
        .is_some_and(|mode| live.agent.approval_mode() != Some(mode))
}

/// The conversation's committed approval mode, as the agent names it.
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

/// How many marked conversations the startup sweep opens at once. Each
/// opening launches its agent, so the sweep is paced rather than unbounded.
const RESUME_CONCURRENCY: usize = 32;

impl ConversationService {
    /// Whether the conversation has turns a restart or a failure left owed,
    /// which the next opening resumes. Asked of the durable marks, not of
    /// the copy resumption keeps, which is filled only after start.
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

    /// Bind where conversations with unfinished turns are marked, and how
    /// long a failure's retry waits. A second bind is ignored. Unbound,
    /// nothing is marked and nothing is resumed.
    pub fn bind_unfinished_turns(&self, marks: Arc<dyn UnfinishedTurns>, backoff: FailureBackoff) {
        if self.inner.sending.unfinished_turns.set(marks).is_ok() {
            let _ = self.inner.sending.failure_backoff.set(backoff);
        }
    }

    /// Open every conversation marked as having unfinished turns, and carry
    /// on what its history says is owed. Run once at start, in the
    /// background. Returns how many were marked.
    ///
    /// A conversation that cannot be opened now (every agent slot taken, its
    /// agent not built) stays marked: its next opening resumes it, and so
    /// does the next start.
    ///
    /// # Errors
    /// The store's error when the marks cannot be read at all.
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

    /// Read the marks into memory, once after a start: what resumes a
    /// conversation outside a principal's gate is counted by it from then
    /// on (`principals::has_work`). Resumption reads them first, unless a
    /// principal's gate is used sooner. Read again only while it fails.
    ///
    /// # Errors
    /// The store's error when the marks cannot be read.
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
                    // A retry still waiting is the retry loop's to run.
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

    /// Open `id` and resume what it owes. When that cannot be done now (it
    /// cannot be opened, or its agent cannot take a turn: the provider is
    /// still down), its retry is scheduled after a backoff, and an agent
    /// that cannot recover in place is closed so the retry opens a new one.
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
            // No try follows now: a window waiting on one says the failure.
            self.inner.live_changes.publish(id);
        }
        if spent || self.inner.retirement.get().is_some() || self.marked(id).is_none() {
            return;
        }
        let mut failed = true;
        if let Some(waiting) = blocked {
            // Under the submission lock, as `after_settle` releases, so a
            // person's message that closes the same agent is ordered with it.
            let _submissions = self.inner.records.mode_changes().lock(id).await;
            if let Some(live) = waiting.upgrade() {
                if stuck(&live).await {
                    // Released before the retry is due, so the retry never
                    // meets the closing agent.
                    if live.agent.is_idle().await {
                        self.release_for_reopen(id, live).await;
                    }
                } else {
                    // Still connecting is not a failure: it waits as long
                    // again, and does not count toward `attempts`.
                    failed = !matches!(
                        live.agent.attachment_status().phase(),
                        AttachmentPhase::Waiting | AttachmentPhase::Starting
                    );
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
        // A deleted conversation has nothing to resume, and its deletion
        // stops whatever it had.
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

    /// Carry on every turn `live`'s history says is owed, when `id` is
    /// marked. Each is resumed by the gateway, under the submission lock, so
    /// it is ordered with every person's message; a share grant's turn only
    /// while that grant still admits it, as a fresh turn of its would be.
    /// False when nothing could be decided now: `id` is not marked, its
    /// agent cannot take a turn, it is retiring, or its approval mode is
    /// not settled.
    pub(in crate::application::service) async fn resume_owed(
        &self,
        id: &ConversationId,
        live: Arc<LiveConversation>,
    ) -> bool {
        let _ = live.join_attachment_owner().await;
        match live.agent.settle_finished_turns().await {
            Ok(0) => {}
            Ok(_) => self.turns_ended(id),
            Err(error) => {
                tracing::warn!(conversation_id = %id, %error, "a finished turn's ending could not be saved; it is saved with the retained history");
            }
        }
        if self.inner.sending.unfinished_turns.get().is_none() || self.marked(id).is_none() {
            return false;
        }
        // An agent that is stuck takes no turn: its retry closes it and
        // opens a new one (`resume_or_retry`, `after_settle`). Its mode is
        // asked under the lock below, where no mode change is half done.
        if live.agent.awaits_close()
            || !matches!(
                live.agent.attachment_status().phase(),
                AttachmentPhase::Attached | AttachmentPhase::Absent
            )
        {
            return false;
        }
        // Not held across the wait for the lock: a delete holds it while it
        // waits for this agent's history to be let go.
        let waiting = Arc::downgrade(&live);
        drop(live);
        let _threads = self.inner.thread_admission.clone().lock_owned().await;
        let Ok(_admission) = self.admit().await else {
            return false;
        };
        let _submissions = self.inner.records.mode_changes().lock(id).await;
        let Some(live) = waiting.upgrade() else {
            return false;
        };
        // A close or a stop that held the lock first let this agent go, and
        // a closed agent's lifecycle opens again for work no one will run:
        // a turn given to it would hold its history until a restart
        // (`a_close_while_a_resumed_agent_opens_lets_its_history_go`). The
        // agent the conversation holds now resumes it, when it opens.
        //
        // One exception: a model or mode change left pending by a control
        // the provider failed mid-turn leaves this agent retiring, and only
        // that change's recovery finishes the retirement. Nobody else asks
        // for it (its caller gave up), so it is asked here, as an opening
        // read would, under the same lock; the next retry resumes the turn
        // on whichever agent the conversation then holds.
        if !self.holds_open(id, &live).await || stuck(&live).await {
            if model_change_left_pending(self, id).await {
                drop(live);
                self.recover_model_for_resumption(SelectionHeld::of_guard(&_submissions), id)
                    .await;
            }
            return false;
        }
        // Its selection is not settled: configuration recovery reconciles the
        // journal before any owed turn resumes. A model change left pending
        // is recovered here (see above); a mode change waits for the turn
        // that holds it.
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
        // The live owed view includes retained decisions. A failed terminal
        // save must be acknowledged before that view can complete recovery.
        if let Err(error) = live
            .agent
            .session_manager()
            .save_retained_lease_records()
            .await
        {
            tracing::warn!(conversation_id = %id, %error, "retained recovery history could not be saved");
            return false;
        }
        self.turns_ended(id);
        let Ok(actor) = ActionContext::new("gateway", "resume_owed", Uuid::new_v4().to_string())
        else {
            return false;
        };
        let non_default_mode = non_default_mode(&live).await;
        // Its attachment can still fail from here, and a successor admitted
        // then would run at the mode the agent was opened with: the agent
        // checks the mode again as it admits each one.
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
        for turn in live.agent.owed_turns().await {
            let Ok(stop_caller) = ConversationCaller::owner_of(
                &owner,
                turn.submitted_by().surface_id(),
                turn.submitted_by().request_id(),
            ) else {
                return false;
            };
            match self
                .captured_stop_actor(id, turn.execution_id().as_str(), &stop_caller)
                .await
            {
                Ok(Some(_)) => {
                    // A confirmed command can outlive its unfinished turn
                    // history after process loss. The Stop owner records that
                    // exact decision without another provider cancellation;
                    // an unconfirmed command still waits on its receipt.
                    match self
                        .finish_confirmed_stop(id, &live, &turn, &stop_caller)
                        .await
                    {
                        Ok(confirmed) => unsettled |= !confirmed,
                        Err(error) => {
                            unsettled = true;
                            tracing::warn!(conversation_id = %id, %error, "confirmed Stop history could not be finished");
                        }
                    }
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
                .resume_decision(&live, id, &turn, non_default_mode)
                .await
            {
                Decision::Resume(held) => held,
                Decision::Decline => {
                    if let Err(error) = live.agent.decline_turn(&turn, actor.clone()).await {
                        unsettled = true;
                        tracing::warn!(conversation_id = %id, execution_id = %turn.execution_id().as_str(), %error, "a declined turn could not be recorded; the next opening tries again");
                    }
                    self.turns_ended(id);
                    continue;
                }
                Decision::Unknown => {
                    unsettled = true;
                    continue;
                }
            };
            match live
                .agent
                .resume_turn_at(&turn, actor.clone(), required_mode)
                .await
            {
                Ok(Resumed::Continued(admission)) => resumed.push(admission),
                Ok(Resumed::ContinuedUnaudited { admission, error }) => {
                    tracing::error!(conversation_id = %id, execution_id = %turn.execution_id().as_str(), %error, "a resumed turn's audit record could not be saved");
                    resumed.push(admission);
                }
                Ok(Resumed::Exhausted) => tracing::warn!(
                    conversation_id = %id,
                    execution_id = %turn.execution_id().as_str(),
                    "a turn with no resumes left is left ended"
                ),
                Ok(Resumed::NotOwed) => self.turns_ended(id),
                Err(error) => {
                    unsettled = true;
                    tracing::warn!(
                        conversation_id = %id,
                        execution_id = %turn.execution_id().as_str(),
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
        for admission in resumed {
            self.watch_receipt(id, live.clone(), admission, true).await;
        }
        // A turn left undecided is retried after a backoff.
        !unsettled
    }

    /// Whether `turn` is resumed, left ended, or cannot be decided now. A
    /// turn its host recorded an outcome for (a budget refusal) is left
    /// ended: its host already decided how it ends. Otherwise the
    /// owner's turn is always resumed. A share grant's only while the grant
    /// still admits it as a fresh turn of its would be, with its revision
    /// held across the resume as a fresh turn holds it across its enqueue: a
    /// revoke lands before (declined here) or after (applies to the
    /// successor's calls). A grant whose policy cannot be read now is not
    /// decided, so a passing storage failure never ends a turn. A shared
    /// person's turn is resumed while a share still lets them use the chat;
    /// the settling task, woken here, ends it if a share ends after.
    async fn resume_decision(
        &self,
        live: &LiveConversation,
        id: &ConversationId,
        turn: &OwedTurn,
        non_default_mode: bool,
    ) -> Decision {
        let ended_by_host = live
            .agent
            .session_manager()
            .snapshot()
            .await
            .is_some_and(|snapshot| {
                snapshot
                    .turn_outcomes
                    .iter()
                    .any(|record| &record.turn == turn.execution_id())
            });
        if ended_by_host {
            return Decision::Decline;
        }
        let grant = match turn.initiation().initiator() {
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

    /// Clear `id`'s mark when its agent is idle and its history lists no
    /// owed turn: each was resumed, or declined, which ends it in history.
    /// Flush retained history before clearing the mark: a live terminal
    /// decision is not proof that its write was acknowledged. Called under
    /// the conversation's submission lock.
    pub(in crate::application::service) async fn clear_if_nothing_owed(
        &self,
        id: &ConversationId,
        live: &LiveConversation,
    ) -> Result<(), ConversationError> {
        if self.inner.retirement.get().is_some()
            || !live.agent.is_idle().await
            || !live.agent.owed_turns().await.is_empty()
        {
            return Ok(());
        }
        // Empty owed work is not an acknowledgement of an earlier decline.
        // Replay the original receipt before retiring its durable recovery mark.
        live.agent
            .retry_declined_turns()
            .await
            .map_err(ConversationError::Agent)?;
        live.agent
            .session_manager()
            .save_retained_lease_records()
            .await?;
        self.clear_mark(id).await
    }

    /// Mark `id` before its agent is given a turn. Durable before it
    /// returns; a conversation this run already marked writes nothing.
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

    /// After one of `id`'s turns settles: once its agent is idle, clear the
    /// mark if its history owes nothing, or schedule a retry when a failure
    /// left work owed. Never while retiring: retirement suspends the agent,
    /// and what it stopped is owed to the next start. Under the
    /// conversation's submission lock, so a submission that settled at once
    /// is decided after it returns, and an agent another holder of the lock
    /// closed or replaced meanwhile is left to it.
    pub(in crate::application::service) async fn after_settle(
        &self,
        id: &ConversationId,
        live: Arc<LiveConversation>,
    ) {
        // A usage limit owes nothing, so the retry below does not run. The
        // continuation, when the preference allows it, is a separate row.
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
        // Not held across the wait for the lock: a delete holds it while it
        // waits for this agent's history to be let go.
        let waiting = Arc::downgrade(&live);
        drop(live);
        let _submissions = self.inner.records.mode_changes().lock(id).await;
        let Some(live) = waiting.upgrade() else {
            return;
        };
        if self.inner.retirement.get().is_some() || !live.agent.is_idle().await {
            return;
        }
        // Anything still owed is retried after a backoff: a failure a retry
        // can fix, and a turn a resume could not decide (a grant's policy
        // unreadable).
        if live.agent.owed_turns().await.is_empty() {
            if let Err(error) = self.clear_if_nothing_owed(id, &live).await {
                tracing::warn!(conversation_id = %id, %error, "settled conversation history could not be acknowledged");
                self.schedule_retry(id, true).await;
            }
            return;
        }
        // Released before the retry is due, so the retry never meets the
        // closing agent.
        if stuck(&live).await {
            self.release_for_reopen(id, live).await;
        }
        self.schedule_retry(id, true).await;
    }

    /// Whether `live`'s agent is settled, or settles within the stop
    /// budget: a failed turn and the work queued behind it settle on their
    /// own, and only then can the agent be closed and opened again. Work
    /// left queued with no attachment to run it, and none opening, waits
    /// for nothing: the close stops it, and the agent opened next carries it
    /// on.
    pub(in crate::application::service) async fn settles(&self, live: &LiveConversation) -> bool {
        let deadline = clock::now() + self.inner.deletion_budgets.stop;
        loop {
            if live.agent.is_idle().await
                || (live.agent.active_execution_id().is_none()
                    && matches!(
                        live.agent.attachment_status().phase(),
                        AttachmentPhase::Absent | AttachmentPhase::Failed(_)
                    ))
            {
                return true;
            }
            if clock::now() >= deadline {
                return false;
            }
            clock::sleep(Duration::from_millis(10)).await;
        }
    }

    /// Whether `live` is the agent `id`'s slot holds now, and nothing is
    /// stopping it. Asked under the conversation's submission lock, which
    /// every close and stop takes before it lets an agent go.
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

    /// Settle a model change left pending, as an opening read does, on the
    /// owner's behalf. A change that cannot be settled now stays pending,
    /// and the next retry asks again.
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

    /// Close `live`, an agent that cannot take its retry, and let its slot go
    /// so the retry opens the conversation again; what it owed stays owed.
    /// The agent holds its history's lease while any handle to it is kept,
    /// so the retry's opening needs it closed first. Nothing is done when
    /// another opening holds the slot now, or it is already stopping.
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

    /// Record that `id`'s next failure retry is due after its backoff, and
    /// wake the retry loop; `failed` counts it as one more failure in a row.
    /// A retry already waiting is kept as it is, so a
    /// later settle neither puts it off nor counts as another failure. Nothing
    /// is done when `id` is not marked. A deferral that cannot be saved still
    /// runs in this process; after a restart the mark alone resumes it.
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
        // A clear that raced the deferral wins: the conversation owes nothing.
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
        // A window already showing the failure learns when the try is due.
        self.inner.live_changes.publish(id);
    }

    /// Run each failure retry when it is due, until the gateway retires:
    /// the conversation is opened, as its owner, and what its history owes
    /// is resumed. Started once, beside [`Self::resume_unfinished`]. Due
    /// retries are taken a few at a time, as the startup sweep takes marks.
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

    /// Clear the unfinished mark only after the same settlement owner has
    /// acknowledged its decision. A failed clear remains a required receipt.
    pub(in crate::application::service) async fn forget_unfinished(
        &self,
        id: &ConversationId,
    ) -> Result<(), ConversationError> {
        if self.marked(id).is_none() {
            return Ok(());
        }
        self.clear_mark(id).await
    }

    /// Clear `id`'s mark.
    pub(in crate::application::service) async fn clear_mark(
        &self,
        id: &ConversationId,
    ) -> Result<(), ConversationError> {
        if self.inner.sending.unfinished_turns.get().is_none() {
            return Ok(());
        }
        self.drop_mark(id).await
    }

    /// Clear `id`'s mark with nothing to record: its conversation is gone
    /// or deleted, and its history with it.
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

    /// Whether the retry loop will still send `id` its owed work by itself,
    /// and when. `None` once it will not: no mark, no loop, the gateway
    /// retiring, or a conversation the loop gave up on and left to its next
    /// opening. A try scheduled or being sent, the last one included, still
    /// follows. The history says which turn is owed; only this says a try
    /// will follow.
    pub fn failure_retry(&self, id: &ConversationId) -> Option<FailureRetry> {
        self.inner.sending.failure_backoff.get()?;
        if self.inner.retirement.get().is_some() {
            return None;
        }
        self.marked(id)
            .filter(|retry| !retry.left)
            .map(|retry| FailureRetry { at_ms: retry.at_ms })
    }

    /// `id`'s unfinished mark and retry, when this run has written or read one.
    pub(in crate::application::service) fn marked(&self, id: &ConversationId) -> Option<Retry> {
        self.inner
            .records
            .read(id, |kept| kept.and_then(|kept| kept.unfinished))
    }
}
