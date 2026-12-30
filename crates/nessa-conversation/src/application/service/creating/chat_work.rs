use super::super::{
    conversation_session, load_conversation, supervised, ConversationCaller, ConversationError,
    ConversationId, ConversationService,
};
use crate::application::{AskForWork, WorkChange, WorkOutcome, WorkStanding};
use nessa_agent_domain::agent_execution::subagents::MAX_READ_PAGE;

impl ConversationService {
    pub async fn work(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<Option<WorkStanding>, ConversationError> {
        self.owner_asks(id, caller).await?;
        match self.inner.environment.working_copies() {
            Some(copies) if !self.works_elsewhere(id)? => copies.work(self.thread_family(id)).await,
            _ => Ok(None),
        }
    }

    pub async fn change_work(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        change: WorkChange,
    ) -> Result<WorkOutcome, ConversationError> {
        let service = self.clone();
        let changed = (self.inner.live_changes.clone(), id.clone());
        supervised(async move {
            let result = service.change_work_now(&id, &caller, change).await;
            changed.0.publish(&changed.1);
            result
        })
        .await
    }

    async fn change_work_now(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        change: WorkChange,
    ) -> Result<WorkOutcome, ConversationError> {
        let _admission = self.admit().await?;
        let _submissions = self.inner.records.mode_changes().lock(id).await;
        self.owner_asks(id, caller).await?;
        let copies = match self.inner.environment.working_copies() {
            Some(copies) if !self.works_elsewhere(id)? => copies,
            _ => return Ok(WorkOutcome::NoWorktree),
        };
        let family = self.thread_family(id);
        if self.family_holds_work(&family).await? {
            return Err(ConversationError::TurnRunning);
        }
        copies
            .change_work(AskForWork {
                chat: family,
                change,
                initiator: caller.principal_id.as_str().to_owned(),
            })
            .await
    }

    async fn owner_asks(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<(), ConversationError> {
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit(&record, caller)?;
        Ok(())
    }

    fn works_elsewhere(&self, id: &ConversationId) -> Result<bool, ConversationError> {
        let Some(machines) = self.inner.environment.other_machines() else {
            return Ok(false);
        };
        let family = self.thread_family(id);
        Ok(machines.own_folder(id)?.is_some() || machines.own_folder(&family)?.is_some())
    }

    async fn family_holds_work(&self, family: &ConversationId) -> Result<bool, ConversationError> {
        if self.holds_work(family).await? {
            return Ok(true);
        }
        let Some(ownership) = self.inner.ownership.as_ref() else {
            return Ok(false);
        };
        let threads = &ownership.coordinator;
        let first = threads.active_lifetime_for_session(&conversation_session(family));
        let mut waiting: Vec<_> = first.into_iter().collect();
        while let Some(parent) = waiting.pop() {
            let mut cursor = None;
            loop {
                let page = threads
                    .children(&parent, cursor.as_ref(), MAX_READ_PAGE)
                    .map_err(|_| ConversationError::Unavailable)?;
                for child in page.children {
                    let id = ConversationId::new(child.session.as_str())
                        .map_err(|_| ConversationError::Unavailable)?;
                    if self.holds_work(&id).await? {
                        return Ok(true);
                    }
                    waiting.push(child.lifetime);
                }
                match page.next {
                    Some(next) => cursor = Some(next),
                    None => break,
                }
            }
        }
        Ok(false)
    }
}
