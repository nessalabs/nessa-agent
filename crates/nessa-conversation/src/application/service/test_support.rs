use super::sending;
use super::{
    ConversationCaller, ConversationService, PersonMessage, SubmissionMode, SubmitFailure, Writer,
};
use crate::application::{
    ConversationError, ConversationRepository, ConversationSummaries, SubmittedMessage,
};
use nessa_agent_domain::agent_execution::executions::{AgentSource, Initiation};
use nessa_agent_engine::handles::Agent;
use nessa_conversation_core::ConversationId;
use nessa_session_view::view::SubmissionReceipt;
use nessa_types::app_identity::ExtensionAppId;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::OwnedMutexGuard;

pub fn project_notice_delivery_id_for_test(
    watcher: &ConversationId,
    chat: &str,
    execution: &str,
) -> String {
    sending::project_notices::delivery_id(watcher, chat, execution)
}

#[derive(Clone)]
pub enum TestWriter {
    Person(Initiation, bool),
    Plugin(ExtensionAppId),
    Agent(AgentSource),
    Relayed {
        source: AgentSource,
        _admission: Arc<OwnedMutexGuard<()>>,
    },
    Internal,
}

impl ConversationService {
    pub async fn test_lock_conversations(&self) -> impl Drop + '_ {
        self.inner.conversations.lock().await
    }

    pub async fn test_owner_moves_moving(
        &self,
    ) -> nessa_auth_ports::application::owner_moves::OwnerMoving {
        self.inner.owner_moves.moving().await
    }

    pub fn test_metadata(&self) -> &dyn ConversationRepository {
        self.inner.metadata.as_ref()
    }

    pub fn test_summaries(&self) -> &dyn ConversationSummaries {
        self.inner.summaries.as_ref()
    }

    #[cfg(unix)]
    pub fn test_waiting_thread_reports(&self) -> usize {
        self.inner.sending.thread_reports.waiting()
    }

    pub async fn test_lock_summary_writes(&self, id: &ConversationId) -> OwnedMutexGuard<()> {
        self.inner.records.summary_writes().lock(id).await
    }

    pub fn test_clock_unix_milliseconds(&self) -> u64 {
        self.inner.clock.unix_milliseconds()
    }

    pub async fn test_submit_as(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        execution_id: String,
        message: SubmittedMessage,
        mode: SubmissionMode,
        writer: TestWriter,
    ) -> Result<SubmissionReceipt, ConversationError> {
        let writer = match writer {
            TestWriter::Person(initiation, remember) => Writer::Person(initiation, remember),
            TestWriter::Plugin(plugin) => Writer::Plugin(plugin),
            TestWriter::Agent(source) => Writer::Agent(source),
            TestWriter::Relayed { source, _admission } => Writer::Relayed { source, _admission },
            TestWriter::Internal => Writer::Internal,
        };
        self.submit_as(id, caller, execution_id, message, mode, writer)
            .await
            .map_err(SubmitFailure::into_error)
    }

    pub async fn test_resolve_agent(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<Agent, ConversationError> {
        Ok(self.resolve(id, caller).await?.agent.clone())
    }

    pub async fn test_live_agent(&self, id: &ConversationId) -> Option<Agent> {
        self.live(id).await.map(|live| live.agent.clone())
    }

    pub async fn test_check_project_message(
        &self,
        source: &crate::application::AgentToolSource,
        chat: &ConversationId,
    ) -> Result<(), ConversationError> {
        self.check_project_message(source, chat).await
    }

    pub async fn test_person_writes(&self, message: PersonMessage) -> Option<impl Drop> {
        self.person_writes(message).await
    }

    pub async fn test_live_app_reviews(
        &self,
        id: &ConversationId,
    ) -> Option<Arc<crate::application::app_reviews::AppReviews>> {
        self.live(id).await.map(|live| live.app_reviews.clone())
    }

    pub async fn test_live_app_epoch(&self, id: &ConversationId) -> Option<u64> {
        self.live(id).await.map(|live| live.app_epoch)
    }

    pub async fn test_fence(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        artifacts: nessa_artifacts::application::ChatArtifacts,
    ) -> Result<impl Send, ConversationError> {
        self.fence(id, caller, artifacts)
            .await
            .map_err(ConversationError::from)
    }

    pub async fn test_pick_due(&self) -> Duration {
        self.pick_due().await
    }

    pub async fn test_auto_pick(
        &self,
        waiting: &crate::application::WaitingAutoPick,
    ) -> Result<(), ConversationError> {
        self.auto_pick(waiting).await
    }

    pub async fn test_withdraw_asks_of(
        &self,
        id: &ConversationId,
        person: &str,
    ) -> Result<(), ConversationError> {
        self.withdraw_asks_of(id, person).await
    }

    pub async fn test_thread_admission(&self, id: &ConversationId) -> OwnedMutexGuard<()> {
        self.thread_admission(id).await
    }

    pub async fn test_record_summary(
        &self,
        id: &ConversationId,
        next: nessa_session_view::domain::ConversationSummary,
        settled_by_principal: Option<&str>,
    ) -> Result<(), ConversationError> {
        self.record_summary(id, next, settled_by_principal).await
    }

    pub fn test_lease_write(
        source: &crate::application::AgentToolSource,
    ) -> Option<nessa_agent_ports::agent_execution::sessions::LeaseWrite> {
        let caller = source.caller();
        let actor = nessa_agent_ports::agent_execution::permissions::ActionContext::new(
            caller.principal_id.as_str(),
            caller.surface_id.as_str(),
            caller.action_id.as_str(),
        )
        .ok()?;
        Some(nessa_agent_ports::agent_execution::sessions::LeaseWrite {
            lease: source.lease_id().clone(),
            turn: Some(source.execution_id().clone()),
            actor,
        })
    }
}
