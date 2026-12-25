use super::{
    resumption::{OwedTurn, Resumed},
    *,
};
use crate::agent_execution::{
    caller_wake::{contain_caller_wake, CallerWaiter},
    executions::{ExecutionAudit, ExecutionRequest, Submitter},
    hooks::HookRegistration,
    permissions::{ActionContext, QuestionAnswer},
    providers::{AgentProvider, ApprovalMode, CloseOutcome},
    sessions::{NoteCandidates, SessionManager},
    traces::GenAiSpan,
};
use nessa_agent_domain::agent_execution::{
    executions::{ExecutionId, ExecutionOutcome, InvocationKind},
    permissions::{PermissionAuthorityError, PermissionId},
};
use std::{future::Future, sync::Arc};

impl Agent {
    pub async fn prepare(
        provider: Arc<dyn AgentProvider>,
        mut session_manager: SessionManager,
        audit: Arc<dyn ExecutionAudit>,
    ) -> Result<Self, AgentInitializationError> {
        let context = session_manager
            .prepare(provider.as_ref())
            .await
            .map_err(|cause| AgentInitializationError::new(cause, None))?;
        Self::prepared(provider, session_manager, context, audit).await
    }

    pub fn read_traces(&self, conversation_id: &str) -> Vec<GenAiSpan> {
        let store = self.inner.traces.as_ref();
        store
            .map(|store| store.read(conversation_id))
            .unwrap_or_default()
    }

    pub fn active_execution_id(&self) -> Option<ExecutionId> {
        self.inner.lifecycle.active()
    }

    pub fn pending_permission(
        &self,
        execution: &ExecutionId,
        permission: &PermissionId,
    ) -> Result<bool, PermissionAuthorityError> {
        let mut reviews = self.listed()?.0.into_iter();
        Ok(reviews.any(|asked| asked.execution_id == *execution && asked.id == *permission))
    }

    pub async fn idle_for_approval_change(&self) -> bool {
        let scheduler = self.inner.scheduler.lock().await;
        scheduler.is_idle() && self.inner.lifecycle.active().is_none()
    }

    pub fn add_hook<E, F>(&self, event: E, callback: F)
    where
        E: HookRegistration<F>,
    {
        self.add_invocation_hook(event.register(callback));
    }

    pub fn invoke(
        &self,
        input: ExecutionRequest,
        submitter: Submitter,
    ) -> AgentFuture<'_, ExecutionOutcome> {
        Box::pin(async move { self.enqueue(input, submitter).await?.wait().await })
    }

    pub async fn enqueue(
        &self,
        input: ExecutionRequest,
        submitter: Submitter,
    ) -> Result<QueueAdmission, AgentError> {
        self.enqueue_kind(
            input,
            submitter,
            InvocationKind::Queued,
            NoteCandidates::default(),
        )
        .await
    }

    pub async fn queued_ids(&self) -> Vec<ExecutionId> {
        let waiter = CallerWaiter::QueuedIds(self.inner.manager.id().clone());
        contain_caller_wake(waiter, async {
            self.inner
                .scheduler
                .lock()
                .await
                .queue
                .pending()
                .into_iter()
                .map(|(id, _)| id)
                .collect()
        })
        .await
    }

    pub fn answer_question(
        &self,
        answer: QuestionAnswer,
    ) -> impl Future<Output = Result<(), AgentError>> + Send + '_ {
        let answered = self.answer_question_known(answer);
        async { answered.await.map_err(|(error, _known)| error) }
    }

    pub fn close(&self, actor: ActionContext) -> AgentFuture<'_, CloseOutcome> {
        Box::pin(async move { self.close_scheduled(actor, Close::Now).await })
    }

    pub fn suspend(&self, actor: ActionContext) -> AgentFuture<'_, CloseOutcome> {
        Box::pin(async move { self.close_scheduled(actor, Close::ForRestart).await })
    }

    async fn close_scheduled(
        &self,
        actor: ActionContext,
        mode: Close,
    ) -> Result<CloseOutcome, AgentError> {
        self.close_scheduled_report(actor, mode)
            .await?
            .into_result()
    }

    pub async fn owed_turns(&self) -> Vec<OwedTurn> {
        let scheduler = self.inner.scheduler.lock().await;
        let active = self.inner.lifecycle.active();
        let live = |id: &ExecutionId| scheduler.holds(id) || active.as_ref() == Some(id);
        self.inner
            .manager
            .read_observed(|snapshot| {
                let Some(snapshot) = snapshot else {
                    return Vec::new();
                };
                saved_turns::owed(snapshot, live)
                    .into_iter()
                    .map(|owed| OwedTurn::of(owed.index, &snapshot.invocations[owed.index]))
                    .collect()
            })
            .await
    }

    pub async fn resume_turn(
        &self,
        turn: &OwedTurn,
        actor: ActionContext,
    ) -> Result<Resumed, AgentError> {
        self.resume_turn_at(turn, actor, None).await
    }

    pub async fn resume_turn_at(
        &self,
        turn: &OwedTurn,
        actor: ActionContext,
        mode: Option<ApprovalMode>,
    ) -> Result<Resumed, AgentError> {
        let agent = self.clone();
        let turn = turn.clone();
        let waiter = CallerWaiter::Admission(turn.execution_id.clone());
        contain_caller_wake(
            waiter,
            self.inner.manager.start(async move {
                let scheduler = agent.inner.scheduler.lock().await;
                agent.resume_in(scheduler, &turn, actor, mode).await
            }),
        )
        .await
        .map_err(|_| AgentError::SubmissionUnresolved)?
    }

    pub fn end_owned_lifetime(&self, actor: ActionContext) -> AgentFuture<'_, CloseOutcome> {
        Box::pin(async move {
            let gate = self.inner.lifecycle.owned_gate();
            let Some(gate) = gate else {
                return self.close_scheduled(actor, Close::Now).await;
            };
            let seal = gate.seal_for_host(&actor).await;
            let cleanup = self.close_scheduled(actor, Close::Now).await;
            let descendants = gate.join_descendants().await;
            combine_owned_close(seal, cleanup, descendants)
        })
    }

    pub fn awaits_close(&self) -> bool {
        self.stopped() == Some(Stopped::NeedsClose)
    }

    pub fn attachment_cleanup_pending(&self) -> bool {
        self.inner.lifecycle.attachment_needs_cleanup()
    }
}

fn combine_owned_close(
    seal: Result<(), AgentError>,
    cleanup: Result<CloseOutcome, AgentError>,
    descendants: Result<(), AgentError>,
) -> Result<CloseOutcome, AgentError> {
    let mut failure = seal.err();
    if let Err(error) = descendants {
        failure = Some(match failure {
            None => error,
            Some(first) => AgentError::MultipleOperationFailures {
                first_error: Box::new(first),
                subsequent_error: Box::new(error),
            },
        });
    }
    match (cleanup, failure) {
        (Ok(outcome), None) => Ok(outcome),
        (Ok(_), Some(error)) | (Err(error), None) => Err(error),
        (Err(error), Some(later)) => Err(AgentError::MultipleOperationFailures {
            first_error: Box::new(error),
            subsequent_error: Box::new(later),
        }),
    }
}

impl lifecycle::SessionLifecycle {
    pub fn attachment_needs_cleanup(&self) -> bool {
        self.attachment.needs_cleanup()
    }
}

impl OwedTurn {
    pub fn dispatched(&self) -> bool {
        self.dispatched
    }
}

impl AgentCloseReport {
    pub fn scheduling(&self) -> &Result<(), AgentError> {
        &self.scheduling
    }
}

impl QueueAdmission {
    pub fn id(&self) -> &ExecutionId {
        &self.id
    }

    pub fn evidence(&self) -> &AdmissionEvidence {
        &self.evidence
    }

    pub async fn wait(self) -> Result<ExecutionOutcome, AgentError> {
        let Self { id, mut result, .. } = self;
        contain_caller_wake(CallerWaiter::Receipt(id), async move {
            loop {
                if let Some(settled) = result.borrow_and_update().clone() {
                    return settled.result;
                }
                result
                    .changed()
                    .await
                    .map_err(|_| AgentError::SubmissionUnresolved)?;
            }
        })
        .await
    }
}
