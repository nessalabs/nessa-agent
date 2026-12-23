use super::super::{
    load_conversation, supervised, ConversationCaller, ConversationError, ConversationId,
    ConversationService,
};
use crate::application::{access_policy::AccessAction, SandboxResetError, SandboxView};
use crate::domain::{Conversation, ConversationRefusal};
use nessa_session_view::view::ConversationSandboxView;
use tokio::sync::broadcast::error::RecvError;

impl ConversationService {
    pub(in crate::application::service) fn sandbox_view(
        &self,
        id: &ConversationId,
    ) -> Option<ConversationSandboxView> {
        let sandboxes = self.inner.environment.sandboxes()?;
        sandboxes.view(&id.to_string()).map(|view| wire(&view))
    }

    pub async fn sandbox_record(
        &self,
        conversation: &str,
    ) -> Result<Option<Conversation>, ConversationError> {
        let Ok(id) = ConversationId::new(conversation) else {
            return Ok(None);
        };
        load_conversation(self.inner.metadata.as_ref(), &id).await
    }

    pub async fn reset_sandbox(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        expected_lease: Option<u64>,
    ) -> Result<Option<ConversationSandboxView>, ConversationError> {
        let service = self.clone();
        let changed = (self.inner.live_changes.clone(), id.clone());
        supervised(async move {
            let result = service
                .reset_sandbox_now(&id, &caller, expected_lease)
                .await;
            changed.0.publish(&changed.1);
            result
        })
        .await
    }

    async fn reset_sandbox_now(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        expected_lease: Option<u64>,
    ) -> Result<Option<ConversationSandboxView>, ConversationError> {
        let _admission = self.admit().await?;
        let _submissions = self.inner.records.mode_changes().lock(id).await;
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit_reader(&record, caller)?;
        match self.access().admit_to(
            AccessAction::SandboxReset,
            &record,
            &caller.organization_id,
            &caller.principal_id,
        ) {
            Ok(()) => {}
            Err(ConversationRefusal::Unavailable) => return Err(ConversationError::Unavailable),
            Err(_) => return Err(ConversationError::SandboxResetDenied),
        }
        let sandboxes = self
            .inner
            .environment
            .sandboxes()
            .ok_or(ConversationError::EnvironmentNotConfigured)?;
        if self.inner.conversations.lock().await.contains_key(id) {
            return Err(ConversationError::TurnRunning);
        }
        if let Some(expected) = expected_lease {
            let (view, _) = self.read_unopened(id, caller).await?;
            let latest = view
                .lease
                .as_ref()
                .and_then(|lease| lease.revision)
                .unwrap_or(0);
            if latest != expected {
                return Err(ConversationError::RevisionChanged);
            }
        }
        match sandboxes
            .reset(&id.to_string(), caller.principal_id.as_str())
            .await
        {
            Ok(view) => Ok(view.as_ref().map(wire)),
            Err(SandboxResetError::TurnRunning) => Err(ConversationError::TurnRunning),
            Err(SandboxResetError::NotLeading | SandboxResetError::Unavailable) => {
                Err(ConversationError::Unavailable)
            }
        }
    }

    pub async fn run_sandbox_changes(&self) {
        let Some(sandboxes) = self.inner.environment.sandboxes() else {
            return;
        };
        let mut changes = sandboxes.changes();
        loop {
            let changed = tokio::select! {
                changed = changes.recv() => changed,
                () = self.retired() => return,
            };
            match changed {
                Ok(conversation) => {
                    if let Ok(id) = ConversationId::new(&conversation) {
                        self.inner.live_changes.publish(&id);
                    }
                }
                Err(RecvError::Lagged(missed)) => {
                    tracing::info!(
                        missed,
                        "sandbox changes were missed; their views refresh on their next change"
                    );
                }
                Err(RecvError::Closed) => return,
            }
        }
    }
}

fn wire(view: &SandboxView) -> ConversationSandboxView {
    ConversationSandboxView {
        state: view.phase.wire(),
        generation: view.generation,
        since_ms: view.since_ms,
        wake_budget_ms: view.wake_budget_ms,
    }
}

pub(in crate::application::service) struct LeaseTurnHook {
    pub(in crate::application::service) hold: std::sync::Weak<dyn crate::application::LeaseHold>,
}

impl nessa_agent_engine::agent_execution::hooks::InvocationHook for LeaseTurnHook {
    fn reviews_permissions(&self) -> bool {
        false
    }

    fn before_invocation(
        &self,
        context: &nessa_agent_engine::agent_execution::hooks::InvocationContext<'_>,
    ) -> Result<(), nessa_agent_ports::agent_execution::hooks::HookError> {
        if let Some(hold) = self.hold.upgrade() {
            hold.turn_starting(context.request.execution_id.as_str());
        }
        Ok(())
    }
}
