use super::super::{
    carried, deleter, deletion_actor, due_again_after, supervise, supervised, waiting_for,
    AskFailure, BackgroundTry, ConfirmedClose, ConversationCaller, ConversationService,
    DeletionsLeft, Fence, FenceFailure, RepositoryFailure, StopBy, DELETION_ATTEMPTS,
    DELETION_RETRY_DELAY,
};
use crate::application::environment::{confirmed_despite, AgentEnd};
use crate::application::mcp_apps::McpAppInitiator;
use crate::application::metadata_target::load_conversation;
use crate::application::provider_sessions::ProviderSessionHandler;
use crate::application::retries::{DeletionRetries, Waiting};
use crate::application::session_key::conversation_session;
use crate::application::{
    AttachmentRelease, AttachmentReleaseCause, ConversationDeletionAuditRecord,
    ConversationDeletionCause, ConversationError, ConversationOwnershipState, DeletionFailures,
    StopCause, StopFailure, UnfinishedDeletions,
};
use crate::domain::{
    Conversation, ConversationDeletion, ProviderSessionErasure, ProviderSessionLink,
};
use futures_util::FutureExt;
use nessa_agent_domain::agent_execution::executions::ExecutionId;
use nessa_agent_domain::agent_execution::leases::LeaseEndCause;
use nessa_agent_domain::agent_execution::sessions::ExecutionSessionId;
use nessa_agent_engine::handles::QueueError;
use nessa_agent_ports::agent_execution::sessions::{
    SessionSnapshot, SessionStorageLease, StorageError,
};
use nessa_artifacts::application::ChatArtifacts;
use nessa_conversation_core::ConversationId;
use std::future::Future;
use std::mem;
use std::panic::AssertUnwindSafe;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{watch, OwnedSemaphorePermit};

#[derive(Clone, Copy)]
enum Standing {
    Own,
    Source,
}

struct AgentSlot {
    permit: Option<OwnedSemaphorePermit>,
    retries: Arc<DeletionRetries>,
}

impl Drop for AgentSlot {
    fn drop(&mut self) {
        drop(self.permit.take());
        self.retries.slot_freed();
    }
}

async fn supervise_carrying_on(
    service: super::super::WeakService,
    retries: Arc<DeletionRetries>,
    retired: watch::Receiver<bool>,
) {
    let alive = service.clone();
    let worker_retries = retries.clone();
    let worker_retired = retired.clone();
    supervise(
        retries,
        retired,
        move || alive.is_alive(),
        move || {
            carry_on(
                service.clone(),
                worker_retries.clone(),
                worker_retired.clone(),
            )
        },
    )
    .await;
}

async fn carry_on(
    service: super::super::WeakService,
    retries: Arc<DeletionRetries>,
    mut retired: watch::Receiver<bool>,
) {
    loop {
        tokio::select! {
            () = retries.woken() => {}
            _ = retired.wait_for(|retired| *retired) => return,
        }
        for claim in retries.claim_due() {
            if *retired.borrow() {
                return;
            }
            let Some(service) = service.upgrade() else {
                return;
            };
            let answer = service.finish_deletion_in_background(&claim.id).await;
            carried(&retries, &claim, answer);
        }
    }
}

impl ConversationService {
    pub async fn remove(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        execution: String,
    ) -> Result<bool, ConversationError> {
        let service = self.clone();
        supervised(async move {
            let _admission = service.admit().await?;
            let actor = caller.actor()?;
            let execution =
                ExecutionId::new(&execution).map_err(|_| ConversationError::InvalidInput)?;
            let live = service.resolve(&id, &caller).await?;
            let queue = live.agent.acting_as(actor.into()).queue();
            match queue.remove(execution.as_str()).await {
                Ok(()) => {
                    service.turns_ended(&id);
                    Ok(true)
                }
                Err(QueueError::NotWaiting) => Ok(false),
                Err(error) => Err(error.into()),
            }
        })
        .await
    }

    #[cfg(any(test, feature = "test-support"))]
    pub async fn delete(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
    ) -> Result<bool, ConversationError> {
        self.delete_with(id, caller, ChatArtifacts::Keep).await
    }

    pub async fn delete_with(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        artifacts: ChatArtifacts,
    ) -> Result<bool, ConversationError> {
        let service = self.clone();
        supervised(async move {
            let _admission = service.admit().await?;
            service
                .delete_admitted(id, caller, artifacts, Standing::Own)
                .await
        })
        .await
    }

    pub(in crate::application::service) async fn delete_beside(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        artifacts: ChatArtifacts,
    ) -> Result<bool, ConversationError> {
        self.delete_admitted(id, caller, artifacts, Standing::Source)
            .await
    }

    async fn delete_admitted(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        artifacts: ChatArtifacts,
        standing: Standing,
    ) -> Result<bool, ConversationError> {
        let mode = self.inner.records.mode_changes().lock(&id).await;
        let fenced = self
            .fence_standing(&id, &caller, artifacts, standing)
            .await?;
        drop(mode);
        self.inner.companions.forget(&id).await;
        self.record_inventory().await;
        let (record, applied, _deleting) = match fenced {
            Fence::Written {
                record,
                applied,
                deleting,
            } => (*record, applied, deleting),
            Fence::FinishedByAnother { applied } => {
                if let Some(record) = load_conversation(self.inner.metadata.as_ref(), &id).await? {
                    if let Some(deletion) = record.deletion() {
                        self.end_deleted_ownership(&id, &deletion_actor(deletion)?)
                            .await?;
                    }
                }
                return Ok(applied);
            }
            Fence::LeftByAnother => {
                return Err(ConversationError::DeletionIncomplete(Box::new(
                    DeletionFailures {
                        another_attempt: true,
                        ..DeletionFailures::default()
                    },
                )))
            }
        };
        if let Some(source) = record.side_of() {
            self.inner.live_changes.publish(source);
        }
        let deleted_by = deleter(&record);
        let finished = self.finish_deletion(record, &deleted_by).await;
        self.close_apps_for_good(&id, &deleted_by);
        match finished {
            Ok(()) => {
                self.inner.ending.retries.finished(&id);
                Ok(applied)
            }
            Err(error) => {
                self.carry_on_if_it_can_finish(&id, &error);
                Err(error)
            }
        }
    }

    async fn record_inventory(&self) {
        let Some(capture) = self.inner.ending.fence_capture.as_ref() else {
            return;
        };
        if let Err(error) = capture.capture().await {
            tracing::warn!(
                ?error,
                "the deletion inventory was not updated after a committed fence"
            );
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub(in crate::application::service) async fn fence(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        artifacts: ChatArtifacts,
    ) -> Result<Fence, FenceFailure> {
        self.fence_standing(id, caller, artifacts, Standing::Own)
            .await
    }

    async fn fence_standing(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        artifacts: ChatArtifacts,
        standing: Standing,
    ) -> Result<Fence, FenceFailure> {
        caller.actor().map_err(|_| FenceFailure::InvalidInput)?;
        let requested_at_ms = self.inner.clock.unix_milliseconds();
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await
            .map_err(RepositoryFailure::from_load)?
            .ok_or(FenceFailure::NotFound)?;
        let located = match standing {
            Standing::Own => {
                self.access()
                    .locates(&record, &caller.organization_id, &caller.principal_id)
            }
            Standing::Source => Ok(record.side_of().is_some()),
        };
        match located {
            Ok(true) => {}
            Ok(false) => return Err(FenceFailure::NotFound),
            Err(_) => return Err(FenceFailure::Repository(RepositoryFailure::Metadata)),
        }
        let requested_at_ms = requested_at_ms.max(record.creation().requested_at_ms());
        let proposed = ConversationDeletion::new(
            caller.organization_id.clone(),
            caller.principal_id.clone(),
            caller.surface_id.clone(),
            caller.action_id.clone(),
            requested_at_ms,
        )
        .map_err(|_| FenceFailure::InvalidInput)?
        .with_artifacts(artifacts == ChatArtifacts::Delete);
        let (deleting, waited) = match self.inner.records.deletions().try_lock(id) {
            Some(guard) => (guard, false),
            None => (self.inner.records.deletions().lock(id).await, true),
        };
        if waited {
            let current = load_conversation(self.inner.metadata.as_ref(), id)
                .await
                .map_err(RepositoryFailure::from_load)?
                .ok_or(FenceFailure::NotFound)?;
            if let Some(decided) = current.deletion() {
                if decided.chose_otherwise(&proposed) {
                    return Err(FenceFailure::ChoseOtherwise);
                }
                let applied = decided.is_same_decision(&proposed);
                return Ok(if decided.erased() {
                    Fence::FinishedByAnother { applied }
                } else {
                    Fence::LeftByAnother
                });
            }
        }
        let record = {
            let _creation = self.inner.records.creation().lock(id).await;
            self.inner
                .metadata
                .record_deletion(id, proposed.clone())
                .await
                .map_err(RepositoryFailure::from_write)?
        };
        let decided = record.deletion().ok_or(RepositoryFailure::Metadata)?;
        if decided.chose_otherwise(&proposed) {
            return Err(FenceFailure::ChoseOtherwise);
        }
        let applied = decided.is_same_decision(&proposed);
        Ok(Fence::Written {
            record: Box::new(record),
            applied,
            deleting,
        })
    }

    pub async fn finish_deletions(&self) -> Result<DeletionsLeft, ConversationError> {
        let UnfinishedDeletions {
            conversations: unfinished,
            unreadable,
        } = self.inner.metadata.unfinished_deletions().await?;
        let mut left = Vec::new();
        for id in unfinished {
            let mut failure = None;
            for attempt in 0..DELETION_ATTEMPTS {
                if attempt > 0 {
                    nessa_timer::clock::sleep(DELETION_RETRY_DELAY * attempt).await;
                }
                match self.finish_deletion_in_background(&id).await {
                    Ok(BackgroundTry::Finished | BackgroundTry::HeldElsewhere) => {
                        failure = None;
                        break;
                    }
                    Err(error) if self.carry_on_if_it_can_finish(&id, &error) => {
                        failure = None;
                        break;
                    }
                    Err(error) => failure = Some(error),
                }
                if self.inner.retirement.get().is_some() {
                    break;
                }
            }
            if let Some(error) = failure {
                tracing::warn!(
                    conversation_id = %id,
                    %error,
                    "a deleted conversation's erasure is still unfinished; the next start tries again"
                );
                left.push((id, error));
            }
            if self.inner.retirement.get().is_some() {
                break;
            }
        }
        Ok(DeletionsLeft {
            unfinished: left,
            unreadable,
        })
    }

    pub(in crate::application::service) fn carry_on_if_it_can_finish(
        &self,
        id: &ConversationId,
        error: &ConversationError,
    ) -> bool {
        let ConversationError::DeletionIncomplete(failures) = error else {
            return false;
        };
        let Some(waiting) = waiting_for(failures) else {
            return false;
        };
        if self.inner.retirement.get().is_some() {
            return false;
        }
        if self.inner.ending.retries.start() {
            let worker = self.downgrade();
            let retries = self.inner.ending.retries.clone();
            let retired = self.inner.retired.subscribe();
            self.spawn_task(supervise_carrying_on(worker, retries, retired));
        }
        let generation = self.inner.ending.retries.wait(id, waiting);
        if waiting == Waiting::ForRelease {
            due_again_after(&self.inner.ending.retries, id, generation, 1);
        }
        true
    }

    async fn finish_deletion_in_background(
        &self,
        id: &ConversationId,
    ) -> Result<BackgroundTry, ConversationError> {
        let service = self.clone();
        let id = id.clone();
        supervised(async move {
            let _admission = service.admit().await?;
            let Some(_deleting) = service.inner.records.deletions().try_lock(&id) else {
                return Ok(BackgroundTry::HeldElsewhere);
            };
            let record = load_conversation(service.inner.metadata.as_ref(), &id)
                .await
                .map_err(RepositoryFailure::from_load)?
                .ok_or(ConversationError::NotFound)?;
            let deleted_by = deleter(&record);
            service.finish_deletion(record, &deleted_by).await?;
            Ok(BackgroundTry::Finished)
        })
        .await
    }

    pub(in crate::application::service) async fn finish_deletion(
        &self,
        record: Conversation,
        deleted_by: &McpAppInitiator,
    ) -> Result<(), ConversationError> {
        let id = record.id().clone();
        match AssertUnwindSafe(self.finish_deletion_steps(record, deleted_by))
            .catch_unwind()
            .await
        {
            Ok(Ok(())) => Ok(()),
            Ok(Err(ConversationError::DeletionIncomplete(failures))) => {
                Err(ConversationError::DeletionIncomplete(failures))
            }
            Ok(Err(error)) => Err(ConversationError::DeletionIncomplete(Box::new(
                DeletionFailures {
                    tombstone: Some(error),
                    ..DeletionFailures::default()
                },
            ))),
            Err(payload) => {
                mem::forget(payload);
                tracing::error!(
                    conversation_id = %id,
                    "a step of a deleted conversation's erasure panicked; it is left unfinished"
                );
                Err(ConversationError::DeletionIncomplete(Box::new(
                    DeletionFailures {
                        interrupted: true,
                        ..DeletionFailures::default()
                    },
                )))
            }
        }
    }

    async fn finish_deletion_steps(
        &self,
        record: Conversation,
        deleted_by: &McpAppInitiator,
    ) -> Result<(), ConversationError> {
        let id = record.id().clone();
        let deletion = record
            .deletion()
            .cloned()
            .ok_or(ConversationError::Metadata)?;
        if deletion.erased() {
            return self
                .end_deleted_ownership(&id, &deletion_actor(&deletion)?)
                .await;
        }
        let actor = deletion_actor(&deletion)?;
        if let Err(error) = self
            .stop_background_tasks(
                super::super::sending::background_tasks::CommandStop::Deleted(&id),
                &actor,
            )
            .await
        {
            return Err(ConversationError::DeletionIncomplete(Box::new(
                DeletionFailures {
                    background_tasks: Some(error),
                    ..DeletionFailures::default()
                },
            )));
        }
        if let Some(services) = &self.inner.chat_services {
            let ended = tokio::select! {
                ended = services.chat_goes(&id) => ended,
                () = self.retired() => Err(ConversationError::Unavailable),
            };
            if let Err(error) = ended {
                return Err(ConversationError::DeletionIncomplete(Box::new(
                    DeletionFailures {
                        services: Some(error),
                        ..DeletionFailures::default()
                    },
                )));
            }
        }
        let slot = self.inner.conversations.lock().await.get(&id).cloned();
        if let Some(slot) = slot {
            let stopped = tokio::select! {
                stopped = self.stop_slot(
                    &id,
                    slot.clone(),
                    StopBy {
                        actor: &actor,
                        ended_by: deleted_by,
                        cause: LeaseEndCause::Closed,
                        end: AgentEnd::Close,
                    },
                    ConfirmedClose::EraseHistory,
                ) => stopped,
                () = self.retired() => Err(StopFailure::Failed(StopCause::GatewayStopping.into())),
            };
            match stopped {
                Ok(()) => {}
                Err(StopFailure::Failed(error))
                    if confirmed_despite(&error, slot.resource_cleanup()).is_some() =>
                {
                    tracing::warn!(conversation_id = %id, %error, "a deletion's stop confirmed cleanup whose record was not saved");
                }
                Err(stop) => {
                    return Err(ConversationError::DeletionIncomplete(Box::new(
                        DeletionFailures {
                            stop: Some(stop),
                            ..DeletionFailures::default()
                        },
                    )))
                }
            }
        }
        let as_deleter = ConversationCaller {
            organization_id: deletion.organization().clone(),
            principal_id: deletion.initiator().clone(),
            surface_id: deletion.surface().to_owned(),
            action_id: deletion.request().to_owned(),
            person: None,
        };
        let artifacts = if deletion.takes_artifacts() {
            ChatArtifacts::Delete
        } else {
            ChatArtifacts::Keep
        };
        let mut failures = DeletionFailures {
            side_chats: self
                .close_side_chats(&id, &as_deleter, artifacts)
                .await
                .err(),
            ..DeletionFailures::default()
        };
        let leased = tokio::select! {
            leased = self.erasure_lease(&id) => leased.map_err(ConversationError::Storage),
            () = self.retired() => Err(ConversationError::Unavailable),
        };
        let mut lost_unreadable = false;
        let lease = match leased {
            Ok(lease) => Some(lease),
            Err(ConversationError::Storage(StorageError::Busy)) => {
                failures.history_leased_elsewhere = true;
                None
            }
            Err(ConversationError::Storage(
                StorageError::Corrupt(_) | StorageError::AnotherVersion { .. },
            )) => {
                lost_unreadable = true;
                Some(None)
            }
            Err(error) => {
                failures.history = Some(error);
                None
            }
        };
        let mut record = record;
        if lost_unreadable && matches!(deletion.provider_session(), ProviderSessionLink::Unread) {
            match self
                .inner
                .metadata
                .record_deletion(record.id(), deletion.after_losing_history())
                .await
            {
                Ok(kept) => record = kept,
                Err(error) => failures.tombstone = Some(error),
            }
        } else if let (ProviderSessionLink::Unread, Some(lease)) =
            (deletion.provider_session(), &lease)
        {
            match self.read_provider_session(&record, lease.as_deref()).await {
                Ok(read) => match self.inner.metadata.record_deletion(record.id(), read).await {
                    Ok(kept) => record = kept,
                    Err(error) => failures.tombstone = Some(error),
                },
                Err(error) => failures.history = Some(error),
            }
        }
        let record = match &lease {
            Some(_) => self.settle_provider_session(record, &mut failures).await,
            None => record,
        };
        let recorded = match Self::deletion_record(&record) {
            None => false,
            Some(evidence) => match self.inner.ending.deletion_audit.record(evidence).await {
                Ok(()) => true,
                Err(error) => {
                    failures.audit = Some(error);
                    false
                }
            },
        };
        if let Some(attachments) = &self.inner.attachments {
            if let Err(error) = attachments
                .release(AttachmentRelease {
                    organization_id: record.organization().clone(),
                    conversation_id: id.clone(),
                    cause: AttachmentReleaseCause::ConversationDeleted,
                    initiator_principal_id: deletion.initiator().clone(),
                    initiator_surface_id: deletion.surface().to_owned(),
                    correlation_id: deletion.request().to_owned(),
                })
                .await
            {
                failures.attachments = Some(error);
            }
        }
        if recorded {
            if lost_unreadable {
                match self
                    .inner
                    .storage
                    .discard_unreadable(conversation_session(&id))
                    .await
                {
                    Ok(()) => {}
                    Err(StorageError::Busy) => {
                        failures.history_leased_elsewhere = true;
                    }
                    Err(error) => {
                        failures.history = Some(ConversationError::Storage(error));
                    }
                }
            }
            if let Some(Some(lease)) = &lease {
                if let Err(error) = lease.erase().await {
                    failures.history = Some(ConversationError::Storage(error));
                }
            }
            self.forget_thread_reports_of(&id).await;
            self.forget_project_notices_of(&id).await;
            if failures.history.is_none() && !failures.history_leased_elsewhere {
                if let Err(error) = self.forget_channel_of(&id).await {
                    failures.summary.get_or_insert(error);
                }
            }
            let _writes = self.inner.records.summary_writes().lock(&id).await;
            if let Err(error) = self.inner.summaries.erase(&id).await {
                failures.summary = Some(error);
            }
            self.decision_traces().erased(
                &self.telemetry(),
                &id,
                self.inner.clock.unix_milliseconds(),
            );
            if let Err(error) = self.inner.environment.erase(&id).await {
                failures.summary.get_or_insert(error);
            }
            if let Err(error) = self.forget_profile(&id, record.organization()).await {
                failures.summary.get_or_insert(error);
            }
            if let Some(store) = self.scheduled_messages() {
                if let Err(error) = store
                    .erase_conversation(&id.to_string(), self.inner.clock.unix_milliseconds())
                    .await
                {
                    failures.schedule = Some(error);
                }
            }
            if let Err(error) = self.release_artifacts(&record, &deletion, &actor).await {
                failures.artifacts = Some(error);
            }
        }
        drop(lease);
        if failures.is_empty() {
            match record
                .deletion()
                .and_then(ConversationDeletion::after_erasure)
            {
                Some(finished) => match self.inner.metadata.record_deletion(&id, finished).await {
                    Ok(_) => return self.end_deleted_ownership(&id, &actor).await,
                    Err(error) => failures.tombstone = Some(error),
                },
                None => failures.tombstone = Some(ConversationError::Metadata),
            }
        }
        tracing::error!(
            conversation_id = %id,
            ?failures,
            "a deleted conversation's erasure did not finish"
        );
        Err(ConversationError::DeletionIncomplete(Box::new(failures)))
    }

    async fn erasure_lease(
        &self,
        id: &ConversationId,
    ) -> Result<Option<Box<dyn SessionStorageLease>>, StorageError> {
        let storage = self.inner.storage.clone();
        let session = conversation_session(id);
        self.while_history_busy(|| {
            let storage = storage.clone();
            let session = session.clone();
            async move { storage.open_existing(session).await }
        })
        .await
    }

    pub(in crate::application::service) async fn while_history_busy<T, F, Fut>(
        &self,
        mut attempt: F,
    ) -> Result<T, StorageError>
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<T, StorageError>>,
    {
        let deadline = nessa_timer::clock::now() + self.inner.deletion_budgets.history_lease;
        loop {
            match attempt().await {
                Err(StorageError::Busy) if nessa_timer::clock::now() < deadline => {
                    nessa_timer::clock::sleep(Duration::from_millis(10)).await;
                }
                result => return result,
            }
        }
    }

    async fn read_provider_session(
        &self,
        record: &Conversation,
        lease: Option<&dyn SessionStorageLease>,
    ) -> Result<ConversationDeletion, ConversationError> {
        let decided = record.deletion().ok_or(ConversationError::Metadata)?;
        let read = match lease {
            Some(lease) => {
                let key = conversation_session(record.id());
                match SessionSnapshot::load_saved(lease, &key)
                    .await
                    .map_err(ConversationError::Storage)?
                {
                    Some(snapshot) => {
                        decided.after_reading(snapshot.provider_context.recorded().cloned())
                    }
                    None => decided.after_losing_history(),
                }
            }
            None => decided.after_reading(None),
        };
        Ok(read)
    }

    async fn settle_provider_session(
        &self,
        record: Conversation,
        failures: &mut DeletionFailures,
    ) -> Conversation {
        let Some(deletion) = record.deletion() else {
            return record;
        };
        let ProviderSessionLink::Recorded(session) = deletion.provider_session() else {
            return record;
        };
        if deletion.provider_erasure().is_some() {
            return record;
        }
        let erasure = match self.erase_provider_session(&record, session.clone()).await {
            Ok(erasure) => erasure,
            Err(AskFailure::NoFreeSlot) => {
                failures.no_agent_slot = true;
                return record;
            }
            Err(AskFailure::Failed(error)) => {
                failures.provider = Some(error);
                return record;
            }
        };
        let settled = deletion.after_provider_erasure(erasure);
        match self
            .inner
            .metadata
            .record_deletion(record.id(), settled)
            .await
        {
            Ok(settled) => settled,
            Err(error) => {
                failures.tombstone = Some(error);
                record
            }
        }
    }

    pub(in crate::application::service) async fn erase_provider_session(
        &self,
        record: &Conversation,
        session: ExecutionSessionId,
    ) -> Result<ProviderSessionErasure, AskFailure> {
        if self
            .inner
            .environment
            .began_elsewhere(record.id())
            .await
            .map_err(AskFailure::Failed)?
        {
            return Ok(ProviderSessionErasure::NoHandler);
        }
        let eraser = match self
            .inner
            .ending
            .provider_sessions
            .handler(record.agent())
            .map_err(AskFailure::Failed)?
        {
            ProviderSessionHandler::NoHandler => return Ok(ProviderSessionErasure::NoHandler),
            ProviderSessionHandler::Ask(eraser) => eraser,
        };
        if self.inner.retirement.get().is_some() {
            return Err(AskFailure::Failed(ConversationError::Unavailable));
        }
        let Ok(permit) = self.inner.ending.agents_asked.clone().try_acquire_owned() else {
            return Err(AskFailure::NoFreeSlot);
        };
        let _slot = AgentSlot {
            permit: Some(permit),
            retries: self.inner.ending.retries.clone(),
        };
        let place = self
            .agent_place(record.id())
            .await
            .map_err(AskFailure::Failed)?;
        let asked = async {
            let erasing = match place {
                Some(place) => eraser.erase_in(session, place),
                None => eraser.erase(session),
            };
            match AssertUnwindSafe(erasing).catch_unwind().await {
                Ok(erased) => erased,
                Err(payload) => {
                    mem::forget(payload);
                    tracing::error!(
                        conversation_id = %record.id(),
                        "the agent's handler panicked while asked to delete its own session"
                    );
                    Err(ConversationError::Unavailable)
                }
            }
        };
        tokio::select! {
            biased;
            () = self.retired() => Err(AskFailure::Failed(ConversationError::Unavailable)),
            erased = asked => erased.map_err(AskFailure::Failed),
        }
    }

    fn deletion_record(record: &Conversation) -> Option<ConversationDeletionAuditRecord> {
        let deletion = record.deletion()?;
        let provider_erasure = deletion.provider_erasure()?;
        let provider_session_id = match deletion.provider_session() {
            ProviderSessionLink::Recorded(session) => Some(session.clone()),
            ProviderSessionLink::Unread
            | ProviderSessionLink::Absent
            | ProviderSessionLink::Unknown => None,
        };
        Some(ConversationDeletionAuditRecord {
            conversation_id: record.id().clone(),
            owner: record.owner().clone(),
            before: ConversationOwnershipState::Owned,
            after: ConversationOwnershipState::Deleted,
            cause: ConversationDeletionCause::CallerRequested,
            initiator_principal_id: deletion.initiator().clone(),
            initiator_surface_id: deletion.surface().to_owned(),
            correlation_id: deletion.request().to_owned(),
            provider_session_id,
            provider_erasure,
            requested_at_ms: deletion.requested_at_ms(),
        })
    }
}
