use super::super::{
    conversation_session, load_conversation, ConversationCaller, ConversationError, ConversationId,
    ConversationService,
};
use nessa_agent_domain::agent_execution::subagents::{LifetimeState, MAX_READ_PAGE};
use nessa_projection::transcript::{lineage, SessionChild, SessionIdentity};

impl ConversationService {
    pub(in crate::application::service) fn thread_family(
        &self,
        id: &ConversationId,
    ) -> ConversationId {
        self.inner
            .ownership
            .as_ref()
            .map(|ownership| {
                ownership
                    .coordinator
                    .root_session(&conversation_session(id))
            })
            .and_then(|root| ConversationId::new(root.as_str()).ok())
            .unwrap_or_else(|| id.clone())
    }

    pub(in crate::application::service) fn copy_holder(
        &self,
        id: &ConversationId,
    ) -> Result<ConversationId, ConversationError> {
        let copies = self.inner.environment.working_copies();
        let owned = self.inner.ownership.as_ref();
        let (Some(copies), Some(owned)) = (copies, owned) else {
            return Ok(id.clone());
        };
        let line = owned.coordinator.session_line(&conversation_session(id));
        for session in line {
            let chat = ConversationId::new(session.as_str())
                .map_err(|_| ConversationError::Unavailable)?;
            if copies.folder(&chat)?.is_some() {
                return Ok(chat);
            }
        }
        Ok(self.thread_family(id))
    }

    pub(in crate::application::service) fn has_a_branch_from_its_starter(
        &self,
        id: &ConversationId,
    ) -> Result<bool, ConversationError> {
        Ok(self.thread_family(id) != *id && self.copy_holder(id)? == *id)
    }

    pub async fn whoami(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<SessionIdentity, ConversationError> {
        let _admission = self.admit().await?;
        self.check_view_access(id, caller).await?;
        let history = self.committed_history(id).await?;
        let (root_conversation_id, parent_conversation_id) =
            lineage(id, history.as_ref().and_then(|h| h.snapshot()));
        let mut subagents = Vec::new();
        let mut delegated_by = None;
        let mut ownership_known = false;
        let mut truncated = false;
        if let Some(ownership) = self.inner.ownership.as_ref() {
            let coordinator = &ownership.coordinator;
            let session = conversation_session(id);
            if let Some(lifetime) = coordinator
                .active_lifetime_for_session(&session)
                .or_else(|| coordinator.child_lifetime_for_session(&session))
            {
                ownership_known = true;
                let reader = ConversationCaller {
                    principal_id: caller.answerer().clone(),
                    person: None,
                    ..caller.clone()
                };
                if let Some(binding) = coordinator.spawn_binding_for_lifetime(&lifetime) {
                    if let Ok(parent) = ConversationId::new(binding.parent_session.as_str()) {
                        if self.check_view_access(&parent, &reader).await.is_ok() {
                            delegated_by = Some(parent.to_string());
                        }
                    }
                }
                let page = coordinator
                    .children(&lifetime, None, MAX_READ_PAGE)
                    .map_err(|_| ConversationError::Unavailable)?;
                truncated = page.next.is_some();
                for child in page.children {
                    let Ok(child_id) = ConversationId::new(child.session.as_str()) else {
                        continue;
                    };
                    let Some(record) =
                        load_conversation(self.inner.metadata.as_ref(), &child_id).await?
                    else {
                        continue;
                    };
                    if self.access().admit_reader(&record, &reader).is_err() {
                        continue;
                    }
                    subagents.push(SessionChild {
                        session_id: child_id.to_string(),
                        title: self.title(&child_id).await,
                        agent: record.agent().map(|agent| agent.name().to_owned()),
                        model: record.model().as_str().to_owned(),
                        open: child.state == LifetimeState::Open,
                    });
                }
            }
        }
        let title = self.title(id).await;
        let active_execution_id = self
            .live(id)
            .await
            .and_then(|live| live.agent.state().running().cloned())
            .map(|execution| execution.as_str().to_owned());
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit_reader(&record, caller)?;
        let guidance = String::from(
            "Use search_transcript for earlier decisions, read_transcript for messages and tools, and read_attachment for retained uploads. Use read_turn for a thread and execution ID. Check create_thread's agent choices or agents.list in the CLI for available agents. The model is the committed selection."
        );
        Ok(SessionIdentity {
            session_id: id.to_string(),
            title,
            root_session_id: root_conversation_id,
            parent_session_id: parent_conversation_id,
            delegated_by,
            active_turn_id: active_execution_id,
            subagents,
            truncated,
            ownership_known,
            guidance,
            agent: record.agent().map(|agent| agent.name().to_owned()),
            model: record.model().as_str().to_owned(),
            approval_mode: record.approval_mode().as_str().to_owned(),
        })
    }
}
