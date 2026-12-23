use super::super::awaits_uploaded_input;
use super::super::initiator_of;
use super::super::let_go;
use super::super::supervised;
use super::super::ConfirmedClose;
use super::super::ConversationCaller;
use super::super::ConversationService;
use super::super::LiveConversation;
use super::super::Reopen;
use super::super::Slot;
use super::super::StopBy;
use super::super::Submissions;
use super::super::RETIRING_AT_ONCE;
use crate::application::environment::confirmed_despite;
use crate::application::environment::AgentEnd;
use crate::application::mcp_apps::McpAppInitiator;
use crate::application::metadata_target::load_conversation;
use crate::application::session_key::conversation_session;
use crate::application::AttachmentRelease;
use crate::application::AttachmentReleaseCause;
use crate::application::ConversationError;
use crate::application::StopFailure;
use futures_util::future::join_all;
use futures_util::FutureExt;
use nessa_agent_domain::agent_execution::leases::LeaseCleanup;
use nessa_agent_domain::agent_execution::leases::LeaseEndCause;
use nessa_agent_engine::agent_execution::agents::Agent;
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_agent_ports::agent_execution::providers::CloseOutcome;
use nessa_agent_ports::agent_execution::sessions::StorageError;
use nessa_conversation_core::ConversationId;
use nessa_projection::IntoView;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::sync::Weak;
use std::time::Duration;
use tokio::sync::oneshot;
use tokio::sync::OwnedMutexGuard;
use tokio::sync::Semaphore;
use tokio::task::JoinHandle;
use uuid::Uuid;

/// How long a stop keeps its place among [`RETIRING_AT_ONCE`]. One still
/// running after this is waiting on its agent, not the store, so it gives its
/// place to the next owner and carries on within its own budget: a crowd of
/// agents that will not stop cannot hold every other owner's stop back
/// (`agents_that_will_not_stop_do_not_hold_back_the_other_stops`).
const RETIRING_PLACE_HELD: Duration = Duration::from_secs(1);

const KEPT_SLOT_CHECK: Duration = Duration::from_secs(5);

const KEPT_SLOT_ASKS: usize = 5;

const KEPT_SLOT_ASK_AGAIN: Duration = Duration::from_secs(1);

/// What a pending-mode close did with the agent and its uploads.
enum PendingClose {
    /// The close confirmed within the budget. `uploads` is this caller's
    /// release, done before the slot is let go.
    Closed {
        uploads: Result<(), ConversationError>,
    },
    /// The close did not confirm within the budget, or it failed. Over budget,
    /// or failed having confirmed the cleanup it could not record
    /// ([`let_go`]), the carry-on lets the uploads go and then releases the
    /// slot; the caller lets nothing go.
    Stopped(StopFailure),
}

impl ConversationService {
    pub async fn close(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
    ) -> Result<(), ConversationError> {
        let service = self.clone();
        let closing = id.clone();
        let closed = supervised(async move {
            let _admission = service.admit().await?;
            let _mode = service.inner.records.mode_changes().lock(&id).await;
            let actor = caller.actor()?;
            // Whose conversation this is comes from the ownership record, before
            // anything else. Letting go of files must not depend on being able
            // to start a provider, so it cannot depend on `resolve` for this.
            let record = load_conversation(service.inner.metadata.as_ref(), &id)
                .await?
                .ok_or(ConversationError::NotFound)?;
            service.access().admit(&record, &caller)?;
            let pending_mode = service.inner.metadata.pending_mode_change(&id).await?;
            // Its apps' end drops what they still hold, each drop reported
            // to the drop recorder there and then: the close answers its own
            // result, not their records (row C15b).
            let (closed, released) = if pending_mode.is_some() {
                let slot = service.inner.conversations.lock().await.get(&id).cloned();
                match slot {
                    Some(slot) => match service
                        .finish_pending_close(
                            &id,
                            slot.clone(),
                            &actor,
                            &initiator_of(&actor),
                            &caller,
                        )
                        .await
                    {
                        // Uploads were let go before the slot, inside the close.
                        PendingClose::Closed { uploads } => (Ok(()), uploads),
                        // The carry-on lets the uploads go, then the slot. This
                        // answer does not mean they stay held.
                        PendingClose::Stopped(StopFailure::OverBudget) => {
                            (Err(ConversationError::ApprovalModeUncertain), Ok(()))
                        }
                        // The agent was let go, and only the record of it was
                        // not saved: the carry-on lets the uploads go, then
                        // the slot, and the close answers the failure.
                        PendingClose::Stopped(StopFailure::Failed(error))
                            if confirmed_despite(&error, slot.resource_cleanup()).is_some() =>
                        {
                            (Err(ConversationError::Agent(error)), Ok(()))
                        }
                        PendingClose::Stopped(_) => {
                            if service.inner.attachments.is_some() {
                                tracing::warn!(
                                    conversation_id = %id,
                                    "a conversation that did not close keeps its uploads"
                                );
                            }
                            (Err(ConversationError::ApprovalModeUncertain), Ok(()))
                        }
                    },
                    None => (Ok(()), service.release_closed_uploads(&id, &caller).await),
                }
            } else {
                let (closed, may_release) = match service.resolve_opening(&id, &caller, true).await
                {
                    Ok((slot, live)) => {
                        let result = service
                            .stopping(
                                &id,
                                slot,
                                None,
                                StopBy {
                                    actor: &actor,
                                    ended_by: &initiator_of(&actor),
                                    cause: LeaseEndCause::Closed,
                                    end: AgentEnd::Close,
                                },
                                ConfirmedClose::ReleaseSlot,
                            )
                            .await;
                        // Let go once its cleanup is confirmed, even when the
                        // record of that was not saved: the close answers that
                        // failure, and the next opening accounts for the lease
                        // (`l7_a_close_whose_cleanup_record_cannot_be_saved_says_so_and_the_next_opening_accounts_for_it`).
                        let closed = match &result {
                            Ok(_) => true,
                            Err(error) => confirmed_despite(error, live.lease.cleanup()).is_some(),
                        };
                        let snapshot = live.agent.session_manager().snapshot().await;
                        // A closed agent runs nothing more, so nothing can still
                        // need the files. An agent that did not close keeps its
                        // saved invocations, and one of those may be a turn that
                        // names images and has not settled.
                        let may_release = closed || !awaits_uploaded_input(snapshot.as_ref());
                        (
                            result.map(|_| ()).map_err(ConversationError::Agent),
                            may_release,
                        )
                    }
                    // No room for another live conversation, a provider that will
                    // not start, storage that will not open: the agent was not
                    // closed, and that is reported. Nothing was read about what it
                    // has queued either, so its files stay where they are and the
                    // next close, which can open it, lets them go.
                    Err(error) => (Err(error.into()), false),
                };
                let released = if may_release {
                    service.release_closed_uploads(&id, &caller).await
                } else if service.inner.attachments.is_some() {
                    tracing::warn!(
                        conversation_id = %id,
                        "a conversation that did not close keeps its uploads"
                    );
                    Ok(())
                } else {
                    Ok(())
                };
                (closed, released)
            };
            match (closed, released) {
                (Ok(()), Ok(())) => Ok(()),
                (Ok(()), Err(release)) => {
                    Err(ConversationError::AttachmentRelease(Box::new(release)))
                }
                (Err(agent), Ok(())) => Err(agent),
                (Err(agent), Err(release)) => Err(ConversationError::CloseIncomplete {
                    agent: Box::new(agent),
                    release: Box::new(release),
                }),
            }
        })
        .await;
        // Turns a closed agent held were cancelled with no invocation to
        // follow. Every close attempt looks, whatever it answers: one that did
        // not close finds nothing new.
        self.turns_ended(&closing);
        closed
    }

    pub(in crate::application::service) async fn close_agents(
        &self,
        actor: &ActionContext,
        submissions: Submissions,
    ) -> Result<(), ConversationError> {
        let slots: Vec<_> = self
            .inner
            .conversations
            .lock()
            .await
            .iter()
            .map(|(id, slot)| (id.clone(), slot.clone()))
            .collect();
        // Give every owner its own bounded attempt. A stalled opening or provider
        // cannot consume another owner's cleanup opportunity, and neither can
        // a crowd: every stop saves its end through the one record store, so
        // thousands started at once all share it and all run out of budget
        // together. At most `RETIRING_AT_ONCE` start at a time, an owner's
        // budget starts when its stop does, and a stop still running after
        // `RETIRING_PLACE_HELD` gives its place to the next.
        let places = tokio::sync::Semaphore::new(RETIRING_AT_ONCE);
        let places = &places;
        let attempts = slots.into_iter().map(|(id, slot)| {
            // Not held while this owner waits for a place, or through the
            // wait for submissions: an agent that a command ahead of this
            // stop lets go of must not keep its history leased here, or the
            // conversation opened again after it answers `Busy`
            // (`a_desktop_stop_stops_the_owner_live_when_it_takes_the_lock`).
            let slot = match submissions {
                Submissions::Drained => Some(slot),
                Submissions::Admitted => {
                    drop(slot);
                    None
                }
            };
            async move {
                let place = places
                    .acquire()
                    .await
                    .expect("retirement's places are never closed");
                let stop = async {
                    match slot {
                        Some(slot) => {
                            self.stop_slot(
                                &id,
                                slot,
                                StopBy {
                                    actor,
                                    ended_by: &McpAppInitiator::System,
                                    cause: LeaseEndCause::Stopped,
                                    // The gateway is going away, not the work:
                                    // what its agents were doing is resumed at
                                    // the next start (`resume_unfinished`).
                                    end: AgentEnd::Suspend,
                                },
                                ConfirmedClose::ReleaseSlot,
                            )
                            .await
                        }
                        None => self.stop_after_submissions(&id, actor).await,
                    }
                };
                tokio::pin!(stop);
                let stopped = tokio::select! {
                    stopped = &mut stop => stopped,
                    () = nessa_timer::clock::sleep(RETIRING_PLACE_HELD) => {
                        drop(place);
                        stop.await
                    }
                };
                // Retirement reports every stop as the agent's error: over its
                // budget is a deadline there.
                stopped.err().map(|stop| {
                    let error = match stop {
                        StopFailure::OverBudget => AgentError::Deadline,
                        StopFailure::Failed(error) => error,
                    };
                    (id.to_string(), error)
                })
            }
        });
        let failures: Vec<_> = join_all(attempts).await.into_iter().flatten().collect();
        if failures.is_empty() {
            Ok(())
        } else {
            Err(ConversationError::Retirement(failures))
        }
    }

    /// Stop one owner, waiting for it to finish opening if it has not, and
    /// release its slot once its cleanup is confirmed ([`let_go`]), which a
    /// stop that answers a failure to save that cleanup's record has also
    /// done. Bounded by
    /// [`ConversationDeletionBudgets::stop`]: running out of time is
    /// [`StopFailure::OverBudget`], its own outcome and never the stop's own
    /// error, which means only that cleanup is unconfirmed; the slot and
    /// supervised SDK work remain owned
    /// (`a_close_that_fails_with_a_deadline_of_its_own_is_not_the_stop_budget`).
    /// Stop the agent of `slot`, its apps ended first by `ended_by` — so
    /// they end, even when the stop does not. What their end drops is
    /// reported there and then, before the agent's close is first awaited:
    /// a caller that gives up on the stop — a select, a budget, a panic —
    /// cannot lose a drop's record, and none takes anything of the stop's
    /// budget (`c15_a_close_whose_stop_runs_past_its_budget_drops_once_as_the_closers`,
    /// where nothing else would end the apps).
    pub(in crate::application::service) async fn stop_slot(
        &self,
        id: &ConversationId,
        slot: Arc<Slot>,
        by: StopBy<'_>,
        on_confirm: ConfirmedClose,
    ) -> Result<(), StopFailure> {
        match nessa_timer::clock::timeout(
            self.inner.deletion_budgets.stop,
            self.stopping(id, slot, None, by, on_confirm),
        )
        .await
        {
            Ok(result) => result.map_err(StopFailure::Failed),
            Err(_) => Err(StopFailure::OverBudget),
        }
    }

    /// A desktop stop of one owner, ordered with its submissions: take the
    /// conversation's submission lock just long enough to mark the owner it
    /// has then as stopping, then stop that owner. A submission between its
    /// checks and its enqueue holds the lock, so it finishes its enqueue
    /// first and the message settles on the stopped agent; one that takes
    /// the lock after the mark is refused (#528). Nothing waits for the lock
    /// while the agent closes.
    ///
    /// The wait for the lock and the stop run on a task of their own, and
    /// share the owner's one stop budget
    /// (`the_wait_for_the_lock_and_the_stop_share_one_budget`). Past it this
    /// answers [`StopFailure::OverBudget`], and the task carries on: it
    /// marks and stops the owner once the lock is free, and lets its slot go
    /// once the close is confirmed
    /// (`a_desktop_stop_that_cannot_take_the_lock_within_its_budget_carries_on`,
    /// `a_stop_that_runs_past_its_budget_carries_on_and_lets_the_agent_go`).
    pub(in crate::application::service) async fn stop_after_submissions(
        &self,
        id: &ConversationId,
        actor: &ActionContext,
    ) -> Result<(), StopFailure> {
        let service = self.clone();
        let id = id.clone();
        let actor = actor.clone();
        let stop = tokio::spawn(async move {
            let submissions = service.inner.records.mode_changes().lock(&id).await;
            // The owner the lock's last holder left: a submission may have
            // released it or opened the conversation again.
            let Some(slot) = service.inner.conversations.lock().await.get(&id).cloned() else {
                return Ok(());
            };
            service
                .stopping(
                    &id,
                    slot,
                    Some(submissions),
                    StopBy {
                        actor: &actor,
                        ended_by: &McpAppInitiator::System,
                        cause: LeaseEndCause::Stopped,
                        end: AgentEnd::Close,
                    },
                    ConfirmedClose::ReleaseSlot,
                )
                .await
        });
        self.join_stop(stop).await
    }

    /// Stop one owner, as [`Self::stop_slot`] does, except a stop past the
    /// budget is not abandoned. This answers [`StopFailure::OverBudget`], and
    /// the stop carries on until the close is confirmed and the slot is
    /// released, as the desktop stop does ([`Self::stop_after_submissions`]).
    /// The slot is gone before the next submission, which opens the
    /// conversation again
    /// (`a_pending_mode_close_past_its_budget_lets_the_agent_go`,
    /// `a_mode_retirement_past_its_budget_lets_the_agent_go`).
    pub(in crate::application::service) async fn stop_and_release(
        &self,
        id: &ConversationId,
        slot: Arc<Slot>,
        actor: &ActionContext,
        ended_by: &McpAppInitiator,
        cause: LeaseEndCause,
        end: AgentEnd,
    ) -> Result<(), StopFailure> {
        let service = self.clone();
        let id = id.clone();
        let actor = actor.clone();
        let ended_by = ended_by.clone();
        let stop = tokio::spawn(async move {
            service
                .stopping(
                    &id,
                    slot,
                    None,
                    StopBy {
                        actor: &actor,
                        ended_by: &ended_by,
                        cause,
                        end,
                    },
                    ConfirmedClose::ReleaseSlot,
                )
                .await
        });
        self.join_stop(stop).await
    }

    /// Stop one owner for a close that retires a pending mode change, as
    /// [`Self::stop_and_release`] does. The slot stays until this close's
    /// uploads are let go, so a conversation that opens again cannot have
    /// those new uploads retired by this close
    /// (`a_pending_mode_close_past_its_budget_lets_the_uploads_go_before_the_slot`).
    ///
    /// Within the budget the caller lets the uploads go, then the task
    /// releases the slot. Past the budget the caller has already answered, so
    /// the task lets the uploads go in that caller's name and only then
    /// releases the slot. Either way the uploads are let go once
    /// (`a_pending_mode_close_within_its_budget_releases_uploads_once`,
    /// `a_pending_mode_close_past_its_budget_lets_the_uploads_go`).
    /// A release that fails after the caller has gone is logged with its
    /// error: the attempt was made, and the failure is not discarded
    /// (`a_pending_mode_close_past_its_budget_still_asks_to_let_the_uploads_go_when_that_fails`).
    pub(in crate::application::service) async fn finish_pending_close(
        &self,
        id: &ConversationId,
        slot: Arc<Slot>,
        actor: &ActionContext,
        ended_by: &McpAppInitiator,
        caller: &ConversationCaller,
    ) -> PendingClose {
        let (confirmed_tx, confirmed_rx) = oneshot::channel();
        // `true` once the caller has let the uploads go. `false` means this
        // task does, which is the path past the budget.
        let (handoff_tx, handoff_rx) = oneshot::channel();
        let stopping_service = self.clone();
        let releasing = self.clone();
        let stop_id = id.clone();
        let release_id = id.clone();
        let release_caller = caller.clone();
        let stop_actor = actor.clone();
        let ended_by = ended_by.clone();
        let slot_for_release = Arc::clone(&slot);
        tokio::spawn(async move {
            let stopped = stopping_service
                .stopping(
                    &stop_id,
                    slot,
                    None,
                    StopBy {
                        actor: &stop_actor,
                        ended_by: &ended_by,
                        cause: LeaseEndCause::Closed,
                        end: AgentEnd::Close,
                    },
                    ConfirmedClose::HoldSlot,
                )
                .await;
            let confirmed = stopping_service.close_releases_owner(
                &stop_id,
                &stopped,
                ConfirmedClose::HoldSlot,
                slot_for_release.resource_cleanup(),
            );
            let _ = confirmed_tx.send(stopped);
            if !confirmed {
                return;
            }
            let caller_released = handoff_rx.await.unwrap_or(false);
            if !caller_released {
                if let Err(error) = releasing
                    .release_closed_uploads(&release_id, &release_caller)
                    .await
                {
                    tracing::error!(
                        conversation_id = %release_id,
                        %error,
                        "a close confirmed after its budget could not let its uploads go"
                    );
                }
            }
            releasing.release_slot(&release_id, &slot_for_release).await;
        });
        match nessa_timer::clock::timeout(self.inner.deletion_budgets.stop, confirmed_rx).await {
            Ok(Ok(Ok(()))) => {
                let uploads = self.release_closed_uploads(id, caller).await;
                let _ = handoff_tx.send(true);
                PendingClose::Closed { uploads }
            }
            Ok(Ok(Err(error))) => PendingClose::Stopped(StopFailure::Failed(error)),
            Ok(Err(_ended)) => {
                PendingClose::Stopped(StopFailure::Failed(AgentError::CleanupUncertain))
            }
            Err(_budget) => {
                let _ = handoff_tx.send(false);
                PendingClose::Stopped(StopFailure::OverBudget)
            }
        }
    }

    /// Let go of the uploads `caller` closed `id` to hold. One release, used
    /// by the caller when the close finishes within its budget and by the
    /// carry-on when it confirms later.
    pub(in crate::application::service) async fn release_closed_uploads(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<(), ConversationError> {
        let Some(attachments) = &self.inner.attachments else {
            return Ok(());
        };
        attachments
            .release(AttachmentRelease {
                organization_id: caller.organization_id.clone(),
                conversation_id: id.clone(),
                cause: AttachmentReleaseCause::ConversationClosed,
                initiator_principal_id: caller.principal_id.clone(),
                initiator_surface_id: caller.surface_id.clone(),
                correlation_id: caller.action_id.clone(),
            })
            .await
    }

    /// Join `stop` for at most the owner's stop budget. Past that, this
    /// answers [`StopFailure::OverBudget`] and detaches the task, which
    /// carries on until the close is confirmed
    /// (`a_stop_that_runs_past_its_budget_carries_on_and_lets_the_agent_go`).
    /// A panic, or the runtime ending the task, is cleanup unconfirmed.
    pub(in crate::application::service) async fn join_stop(
        &self,
        stop: JoinHandle<Result<(), AgentError>>,
    ) -> Result<(), StopFailure> {
        match nessa_timer::clock::timeout(self.inner.deletion_budgets.stop, stop).await {
            Ok(Ok(stopped)) => stopped.map_err(StopFailure::Failed),
            Ok(Err(_ended)) => Err(StopFailure::Failed(AgentError::CleanupUncertain)),
            Err(_) => Err(StopFailure::OverBudget),
        }
    }

    // The registered lifetime owner must retain the same Agent/SessionManager
    // across failed evidence writes. Only deletion's explicit erasure handoff
    // consumes unsaved history; ordinary unowned release keeps its contract.
    pub(in crate::application::service) fn close_releases_owner(
        &self,
        id: &ConversationId,
        closed: &Result<(), AgentError>,
        on_confirm: ConfirmedClose,
        resources: Option<LeaseCleanup>,
    ) -> bool {
        closed.is_ok()
            || (let_go(closed, resources)
                && (on_confirm == ConfirmedClose::EraseHistory
                    || !self.inner.ownership.get().is_some_and(|ownership| {
                        ownership
                            .coordinator
                            .active_lifetime_for_session(&conversation_session(id))
                            .is_some()
                    })))
    }

    /// Stop the agent of `slot`, however long that takes: mark it as
    /// stopping, so it takes no more work, wait for it to finish opening if
    /// it has not, end its apps by `ended_by`, and close it. Once the close
    /// is confirmed, [`ConfirmedClose::ReleaseSlot`] releases the slot.
    /// [`ConfirmedClose::HoldSlot`] leaves it, so the caller can let the
    /// uploads go before the slot is released.
    ///
    /// `submissions` is the conversation's submission lock when the caller
    /// took it to order this stop with them. It is held while the owner is
    /// marked, through an opening it waits for, and until its apps are
    /// ended; never while the agent closes, so nothing else on the
    /// conversation waits for the close
    /// (`a_send_during_a_desktop_stop_is_refused_and_the_next_opens_again`).
    pub(in crate::application::service) async fn stopping(
        &self,
        id: &ConversationId,
        slot: Arc<Slot>,
        submissions: Option<OwnedMutexGuard<()>>,
        by: StopBy<'_>,
        on_confirm: ConfirmedClose,
    ) -> Result<(), AgentError> {
        let StopBy {
            actor,
            ended_by,
            cause,
            end,
        } = by;
        slot.stopping.store(true, Ordering::SeqCst);
        let mut submissions = submissions;
        loop {
            let ready = slot.ready.notified();
            tokio::pin!(ready);
            ready.as_mut().enable();
            if let Some(value) = slot.value.get() {
                return match value {
                    Ok(live) => {
                        self.end_apps(id, live, ended_by);
                        // Its apps ended before the lock is let go of: an
                        // app's message refused by the mark finds its opening
                        // ended, and is M10
                        // (`m10_a_message_after_a_desktop_stops_mark_is_refused_and_opens_nothing`).
                        drop(submissions.take());
                        // Closed for good, it owes nothing: a turn a restart
                        // cut off, or a failure left to retry, ends with it
                        // rather than waiting unresolved for a resume that
                        // will not come
                        // (`a_close_ends_the_turns_a_restart_cut_off`).
                        let owed = if end == AgentEnd::Close {
                            live.agent.owed_turns().await
                        } else {
                            Vec::new()
                        };
                        let closed = self
                            .close_leased(live, cause, actor.clone(), end)
                            .await
                            .map(|_| ());
                        let mut decline_failure: Option<AgentError> = None;
                        if end == AgentEnd::Close {
                            for turn in owed {
                                if let Err(error) =
                                    live.agent.decline_turn(&turn, actor.clone()).await
                                {
                                    decline_failure = Some(match decline_failure {
                                        None => error.clone(),
                                        Some(first) => {
                                            first.with_independent_failure(error.clone())
                                        }
                                    });
                                    tracing::warn!(conversation_id = %id, execution_id = %turn.execution_id().as_str(), %error, "a turn the close ends could not be recorded ended; it stays marked, and the next start resumes it");
                                }
                            }
                        }
                        // Physical cleanup continues despite a historical settlement failure.
                        // Neither a successful close nor an empty owed list acknowledges it.
                        let closed = match (decline_failure, closed) {
                            (None, closed) => closed,
                            (Some(error), Ok(())) => Err(error),
                            (Some(first), Err(second)) => {
                                Err(first.with_independent_failure(second))
                            }
                        };
                        let closed = if end == AgentEnd::Close && closed.is_ok() {
                            self.forget_unfinished(id)
                                .await
                                .map_err(|error| match error {
                                    ConversationError::Storage(error) => AgentError::Storage(error),
                                    ConversationError::Agent(error) => error,
                                    error => {
                                        AgentError::Storage(StorageError::Io(error.to_string()))
                                    }
                                })
                        } else {
                            closed
                        };
                        // Owned cleanup keeps its actual evidence writer until
                        // acknowledgement. Unowned reopening, or the durable
                        // deletion's explicit erasure handoff, can relinquish
                        // an attachment after physical confirmation alone.
                        if self.close_releases_owner(id, &closed, on_confirm, live.lease.cleanup())
                        {
                            // Closed for good: whatever it was doing ended
                            // with it, so a restart has nothing to resume.
                            let _ = live.join_attachment_owner().await;
                            if on_confirm != ConfirmedClose::HoldSlot {
                                self.release_slot(id, &slot).await;
                            }
                        } else if on_confirm == ConfirmedClose::ReleaseSlot {
                            if let Some(accounted) = live.lease.accounted() {
                                if !slot.asking_again.swap(true, Ordering::SeqCst) {
                                    self.stop_again_when_accounted(
                                        id.clone(),
                                        Arc::downgrade(&slot),
                                        accounted,
                                        (cause, end),
                                    );
                                }
                            }
                        }
                        closed
                    }
                    // One rule for a failed opening: while it may still hold
                    // what it launched, its stop cannot be confirmed.
                    Err(failed) if failed.holds => Err(AgentError::CleanupUncertain),
                    Err(failure) => {
                        slot.acquisition
                            .stop(self.inner.deletion_budgets.stop)
                            .await?;
                        if let Some(switch) = &failure.pending_diagnostic {
                            self.note_switch_failure(switch, &failure.cause)
                                .await
                                .map_err(|_| AgentError::CleanupUncertain)?;
                        }
                        if on_confirm != ConfirmedClose::HoldSlot {
                            self.release_slot(id, &slot).await;
                        }
                        Ok(())
                    }
                };
            }
            ready.await;
        }
    }

    /// Close `live`'s agent under its lease for `cause`, on a task of its
    /// own: a caller that stops waiting — a budget, a dropped request — does
    /// not stop the lease's end from being recorded, the close from being
    /// confirmed, or an interrupted lease from being accounted for later.
    /// The cleanup deadline is the stop budget, the one bound this gateway
    /// already gives a stop.
    pub(in crate::application::service) async fn close_leased(
        &self,
        live: &Arc<LiveConversation>,
        cause: LeaseEndCause,
        actor: ActionContext,
        end: AgentEnd,
    ) -> Result<CloseOutcome, AgentError> {
        let live = live.clone();
        let deadline = self.inner.deletion_budgets.stop;
        tokio::spawn(async move {
            live.lease
                .close(&live.agent, cause, actor, deadline, end)
                .await
        })
        .await
        .unwrap_or(Err(AgentError::CleanupUncertain))
    }

    /// Ask a kept stop again when the environment can account for
    /// its lease (`docs/state/services/gateway/sandbox-lost-lease.md`). The
    /// slot stays kept, and the conversation closed, until that stop
    /// confirms. Nothing is asked once the slot is gone or holds another
    /// opening. The gateway asks, not the person whose stop was kept.
    pub(in crate::application::service) fn stop_again_when_accounted(
        &self,
        id: ConversationId,
        slot: std::sync::Weak<Slot>,
        accounted: crate::application::EnvironmentFuture<'static, ()>,
        by: (LeaseEndCause, AgentEnd),
    ) {
        let service = self.clone();
        tokio::spawn(async move {
            let mut accounted = accounted;
            for _ in 0..KEPT_SLOT_ASKS {
                loop {
                    tokio::select! {
                        () = &mut accounted => break,
                        () = service.retired() => return,
                        () = nessa_timer::clock::sleep(KEPT_SLOT_CHECK) => {
                            if slot.strong_count() == 0 {
                                return;
                            }
                        }
                    }
                }
                let Some(slot) = slot.upgrade() else {
                    return;
                };
                let current = service.inner.conversations.lock().await.get(&id).cloned();
                if !current.is_some_and(|current| Arc::ptr_eq(&current, &slot)) {
                    return;
                }
                let Ok(actor) = ActionContext::new(
                    "gateway",
                    "lease_accounted",
                    format!("accounted-{}", Uuid::new_v4()),
                ) else {
                    return;
                };
                let (cause, end) = by;
                let stopped = service
                    .stop_and_release(
                        &id,
                        slot.clone(),
                        &actor,
                        &McpAppInitiator::System,
                        cause,
                        end,
                    )
                    .await;
                let Err(stop) = stopped else {
                    tracing::info!(conversation_id = %id, "a kept stop confirmed once its environment accounted for the lease");
                    return;
                };
                tracing::warn!(conversation_id = %id, ?stop, "a stop asked again after its environment accounted for the lease did not confirm cleanup");
                let again = slot
                    .value
                    .get()
                    .and_then(|live| live.as_ref().ok())
                    .and_then(|live| live.lease.accounted());
                let Some(again) = again else {
                    return;
                };
                accounted = again;
                nessa_timer::clock::sleep(KEPT_SLOT_ASK_AGAIN).await;
            }
        });
    }

    /// Close the agent `slot` holds, which stopped itself and waits for that
    /// close, and let the slot go so the next resolve opens the conversation
    /// again. A close that cannot be confirmed keeps the slot, stopping, and
    /// the message that asked is refused as closed.
    pub(in crate::application::service) async fn reopen_ended(
        &self,
        id: &ConversationId,
        slot: Arc<Slot>,
        reason: Reopen,
    ) {
        let Ok(actor) = ActionContext::new(
            "gateway",
            "agent_ended",
            format!("ended-{}", Uuid::new_v4()),
        ) else {
            return;
        };
        match reason {
            Reopen::Ended => {
                tracing::warn!(conversation_id = %id, "the agent stopped itself; closing it to open the conversation again")
            }
            Reopen::ReachMoved => {
                tracing::info!(conversation_id = %id, "the chat's MCP reach moved since its agent opened; closing it to open the conversation again")
            }
        }
        // What it owed stays owed: the agent opened next resumes it.
        if let Err(stop) = self
            .stop_and_release(
                id,
                slot,
                &actor,
                &McpAppInitiator::System,
                LeaseEndCause::Stopped,
                AgentEnd::Suspend,
            )
            .await
        {
            tracing::warn!(conversation_id = %id, ?stop, "an ended agent's close did not confirm cleanup");
        }
    }
}
