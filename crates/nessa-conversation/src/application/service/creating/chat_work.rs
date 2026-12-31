use super::super::{
    conversation_session, load_conversation, supervised, ConversationCaller, ConversationError,
    ConversationId, ConversationService,
};
use crate::application::{AskForWork, WorkChange, WorkOutcome, WorkStanding};
use nessa_agent_domain::agent_execution::subagents::MAX_READ_PAGE;
use nessa_timer::clock;
use std::time::Duration;
use tokio::sync::OwnedMutexGuard;

const MOST_WAIT_FOR_A_CHAT: Duration = Duration::from_secs(5);

impl ConversationService {
    pub async fn work(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<Option<WorkStanding>, ConversationError> {
        self.owner_asks(id, caller).await?;
        match self.inner.environment.working_copies() {
            Some(copies) if !self.works_elsewhere(id)? => copies.work(self.copy_holder(id)?).await,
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
        let _threads = self.thread_admission(id).await;
        let _admission = self.admit().await?;
        self.owner_asks(id, caller).await?;
        let holder = self.copy_holder(id)?;
        let chats = self.all_touched(&holder, id)?;
        let _held = self.nothing_starts_in(&chats).await?;
        self.owner_asks(id, caller).await?;
        self.still_stands(&holder).await?;
        let copies = match self.inner.environment.working_copies() {
            Some(copies) if !self.works_elsewhere(id)? => copies,
            _ => return Ok(WorkOutcome::NoWorktree),
        };
        for chat in &chats {
            if self.holds_work(chat).await? {
                return Err(ConversationError::TurnRunning);
            }
        }
        copies
            .change_work(AskForWork {
                chat: holder,
                change,
                initiator: caller.principal_id.as_str().to_owned(),
            })
            .await
    }

    pub(super) async fn owner_asks(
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

    async fn still_stands(&self, family: &ConversationId) -> Result<(), ConversationError> {
        match load_conversation(self.inner.metadata.as_ref(), family).await? {
            Some(record) if record.deletion().is_none() => Ok(()),
            _ => Err(ConversationError::Deleted),
        }
    }

    pub(super) fn works_elsewhere(&self, id: &ConversationId) -> Result<bool, ConversationError> {
        let Some(machines) = self.inner.environment.other_machines() else {
            return Ok(false);
        };
        let holder = self.copy_holder(id)?;
        Ok(machines.own_folder(id)?.is_some() || machines.own_folder(&holder)?.is_some())
    }

    async fn nothing_starts_in(
        &self,
        chats: &[ConversationId],
    ) -> Result<Vec<OwnedMutexGuard<()>>, ConversationError> {
        let all_held = async {
            let mut held = Vec::with_capacity(chats.len());
            for chat in chats {
                held.push(self.inner.records.mode_changes().lock(chat).await);
            }
            held
        };
        clock::timeout(MOST_WAIT_FOR_A_CHAT, all_held)
            .await
            .map_err(|_| ConversationError::TurnRunning)
    }

    fn all_touched(
        &self,
        holder: &ConversationId,
        id: &ConversationId,
    ) -> Result<Vec<ConversationId>, ConversationError> {
        let mut chats = self.all_in(holder)?;
        chats.push(id.clone());
        if let Some(starter) = self.starter(holder)? {
            chats.extend(self.all_in(&self.copy_holder(&starter)?)?);
            chats.push(starter);
        }
        chats.sort_by_key(ToString::to_string);
        chats.dedup();
        Ok(chats)
    }

    fn starter(&self, id: &ConversationId) -> Result<Option<ConversationId>, ConversationError> {
        let Some(owned) = self.inner.ownership.as_ref() else {
            return Ok(None);
        };
        let line = owned.coordinator.session_line(&conversation_session(id));
        line.get(1)
            .map(|session| ConversationId::new(session.as_str()))
            .transpose()
            .map_err(|_| ConversationError::Unavailable)
    }

    fn all_in(&self, holder: &ConversationId) -> Result<Vec<ConversationId>, ConversationError> {
        let mut chats = vec![holder.clone()];
        let threads = self
            .inner
            .ownership
            .as_ref()
            .map(|owned| &owned.coordinator);
        let session = conversation_session(holder);
        let first = threads.and_then(|threads| threads.active_lifetime_for_session(&session));
        let mut waiting: Vec<_> = first.into_iter().collect();
        while let (Some(threads), Some(parent)) = (threads, waiting.pop()) {
            let mut cursor = None;
            loop {
                let page = threads
                    .children(&parent, cursor.as_ref(), MAX_READ_PAGE)
                    .map_err(|_| ConversationError::Unavailable)?;
                for child in page.children {
                    let id = ConversationId::new(child.session.as_str());
                    let id = id.map_err(|_| ConversationError::Unavailable)?;
                    if self.copy_holder(&id)? == *holder {
                        chats.push(id);
                    }
                    waiting.push(child.lifetime);
                }
                match page.next {
                    Some(next) => cursor = Some(next),
                    None => break,
                }
            }
        }
        Ok(chats)
    }
}
