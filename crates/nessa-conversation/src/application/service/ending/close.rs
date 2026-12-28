use super::super::{
    awaits_uploaded_input, initiator_of, let_go, supervised, ConfirmedClose, ConversationCaller,
    ConversationService, LiveConversation, Reopen, Slot, StopBy, Submissions, RETIRING_AT_ONCE,
};
use crate::application::environment::{confirmed_despite, AgentEnd};
use crate::application::mcp_apps::McpAppInitiator;
use crate::application::metadata_target::load_conversation;
use crate::application::session_key::conversation_session;
use crate::application::{
    AttachmentRelease, AttachmentReleaseCause, ConversationError, StopCause, StopFailure, StopFault,
};
use futures_util::future::join_all;
use nessa_agent_domain::agent_execution::leases::{LeaseCleanup, LeaseEndCause};
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_agent_ports::agent_execution::providers::CloseOutcome;
use nessa_agent_ports::agent_execution::sessions::StorageError;
use nessa_conversation_core::ConversationId;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{oneshot, OwnedMutexGuard};
use tokio::task::JoinHandle;
use uuid::Uuid;

const RETIRING_PLACE_HELD: Duration = Duration::from_secs(1);

const KEPT_SLOT_CHECK: Duration = Duration::from_secs(5);

const KEPT_SLOT_ASKS: usize = 5;

const KEPT_SLOT_ASK_AGAIN: Duration = Duration::from_secs(1);

enum PendingClose {
    Closed {
        uploads: Result<(), ConversationError>,
    },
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
            let record = load_conversation(service.inner.metadata.as_ref(), &id)
                .await?
                .ok_or(ConversationError::NotFound)?;
            service.access().admit(&record, &caller)?;
            let pending_mode = service.inner.metadata.pending_mode_change(&id).await?;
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
                        PendingClose::Closed { uploads } => (Ok(()), uploads),
                        PendingClose::Stopped(StopFailure::OverBudget) => {
                            (Err(ConversationError::ApprovalModeUncertain), Ok(()))
                        }
                        PendingClose::Stopped(StopFailure::Failed(error))
                            if confirmed_despite(&error, slot.resource_cleanup()).is_some() =>
                        {
                            (Err(ConversationError::AgentKept(error)), Ok(()))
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
                        let closed = match &result {
                            Ok(_) => true,
                            Err(error) => confirmed_despite(error, live.lease.cleanup()).is_some(),
                        };
                        let snapshot = live.agent.session().snapshot().await;
                        let may_release = closed || !awaits_uploaded_input(snapshot.as_ref());
                        (
                            result.map(|_| ()).map_err(ConversationError::AgentKept),
                            may_release,
                        )
                    }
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
        let places = tokio::sync::Semaphore::new(RETIRING_AT_ONCE);
        let places = &places;
        let attempts = slots.into_iter().map(|(id, slot)| {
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
                stopped.err().map(|stop| {
                    let error = match stop {
                        StopFailure::OverBudget => StopCause::OutOfTime.into(),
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

    async fn finish_pending_close(
        &self,
        id: &ConversationId,
        slot: Arc<Slot>,
        actor: &ActionContext,
        ended_by: &McpAppInitiator,
        caller: &ConversationCaller,
    ) -> PendingClose {
        let (confirmed_tx, confirmed_rx) = oneshot::channel();
        let (handoff_tx, handoff_rx) = oneshot::channel();
        let stopping_service = self.clone();
        let releasing = self.clone();
        let stop_id = id.clone();
        let release_id = id.clone();
        let release_caller = caller.clone();
        let stop_actor = actor.clone();
        let ended_by = ended_by.clone();
        let slot_for_release = Arc::clone(&slot);
        self.spawn_task(async move {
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
                PendingClose::Stopped(StopFailure::Failed(StopCause::Unreleased.into()))
            }
            Err(_budget) => {
                let _ = handoff_tx.send(false);
                PendingClose::Stopped(StopFailure::OverBudget)
            }
        }
    }

    async fn release_closed_uploads(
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

    async fn join_stop(&self, stop: JoinHandle<Result<(), StopFault>>) -> Result<(), StopFailure> {
        match nessa_timer::clock::timeout(self.inner.deletion_budgets.stop, stop).await {
            Ok(Ok(stopped)) => stopped.map_err(StopFailure::Failed),
            Ok(Err(_ended)) => Err(StopFailure::Failed(StopCause::Unreleased.into())),
            Err(_) => Err(StopFailure::OverBudget),
        }
    }

    fn close_releases_owner(
        &self,
        id: &ConversationId,
        closed: &Result<(), StopFault>,
        on_confirm: ConfirmedClose,
        resources: Option<LeaseCleanup>,
    ) -> bool {
        closed.is_ok()
            || (let_go(closed, resources)
                && (on_confirm == ConfirmedClose::EraseHistory
                    || !self.inner.ownership.as_ref().is_some_and(|ownership| {
                        ownership
                            .coordinator
                            .active_lifetime_for_session(&conversation_session(id))
                            .is_some()
                    })))
    }

    pub(in crate::application::service) async fn stopping(
        &self,
        id: &ConversationId,
        slot: Arc<Slot>,
        submissions: Option<OwnedMutexGuard<()>>,
        by: StopBy<'_>,
        on_confirm: ConfirmedClose,
    ) -> Result<(), StopFault> {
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
                        drop(submissions.take());
                        let owed = if end == AgentEnd::Close {
                            live.agent.recovery().list().await
                        } else {
                            Vec::new()
                        };
                        let closed = self
                            .close_leased(live, cause, actor.clone(), end)
                            .await
                            .map(|_| ());
                        let recovery = live.agent.acting_as(actor.clone().into()).recovery();
                        let mut causes = Vec::new();
                        for owed in owed {
                            if let Err(error) = recovery.decline(owed.id()).await {
                                tracing::warn!(conversation_id = %id, execution_id = %owed.run(), %error, "a turn the close ends could not be recorded ended; it stays marked, and the next start resumes it");
                                causes.push(StopCause::from(&error));
                            }
                        }
                        self.turns_ended(id);
                        if let Err(fault) = closed {
                            causes.extend(fault.into_causes());
                        }
                        if end == AgentEnd::Close && causes.is_empty() {
                            if let Err(error) = self.forget_unfinished(id).await {
                                causes.push(StopCause::MarkKept(match error {
                                    ConversationError::Storage(error) => error,
                                    error => StorageError::Io(error.to_string()),
                                }));
                            }
                        }
                        let closed = StopFault::check(causes);
                        if self.close_releases_owner(id, &closed, on_confirm, live.lease.cleanup())
                        {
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
                    Err(failed) if failed.holds => Err(StopCause::Unreleased.into()),
                    Err(failure) => {
                        slot.acquisition
                            .stop(self.inner.deletion_budgets.stop)
                            .await?;
                        if let Some(switch) = &failure.pending_diagnostic {
                            self.note_switch_failure(switch, &failure.cause)
                                .await
                                .map_err(|_| StopCause::Unreleased)?;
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

    pub(in crate::application::service) async fn close_leased(
        &self,
        live: &Arc<LiveConversation>,
        cause: LeaseEndCause,
        actor: ActionContext,
        end: AgentEnd,
    ) -> Result<CloseOutcome, StopFault> {
        let live = live.clone();
        let deadline = self.inner.deletion_budgets.stop;
        let task = tokio::spawn(async move {
            live.lease
                .close(&live.agent, cause, actor, deadline, end)
                .await
        });
        task.await.unwrap_or(Err(StopCause::Unreleased.into()))
    }

    pub(in crate::application::service) fn stop_again_when_accounted(
        &self,
        id: ConversationId,
        slot: std::sync::Weak<Slot>,
        accounted: crate::application::EnvironmentFuture<'static, ()>,
        by: (LeaseEndCause, AgentEnd),
    ) {
        let service = self.clone();
        self.spawn_task(async move {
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
