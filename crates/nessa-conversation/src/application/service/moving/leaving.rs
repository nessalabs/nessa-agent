use super::super::{
    ending::parking::ParkWhen,
    load_conversation,
    records::{ConversationRecords, SelectionHeld},
    ConversationCaller, ConversationError, ConversationService,
};
use crate::application::{
    AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource, AccessSubject,
    PlaceRefused, RequestShape, Still,
};
use nessa_agent_ports::agent_execution::sessions::HandoffKind;
use nessa_auth_ports::domain::{AppNamespace, Owner};
use nessa_conversation_core::ConversationId;
use std::{fmt, future::Future};

#[derive(Debug)]
pub enum NotLeft {
    AtWork,
    OfItsProject,
    OfAnApp,
    BesideAnother,
    ThreadsAtWork,
    ServicesRun,
    Failed(ConversationError),
}

impl fmt::Display for NotLeft {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AtWork => {
                f.write_str("this chat is at work. Stop it or wait until it is done, then move it")
            }
            Self::OfItsProject => {
                f.write_str("this chat leads its project, so it stays with the project")
            }
            Self::OfAnApp => f.write_str("this chat belongs to an app on this computer"),
            Self::BesideAnother => {
                f.write_str("this is a side chat. Move the chat it belongs to instead")
            }
            Self::ThreadsAtWork => f.write_str(
                "threads of this chat are still at work. Wait until they are done, then move it",
            ),
            Self::ServicesRun => {
                f.write_str("a server of this chat still runs here. Stop it, then move the chat")
            }
            Self::Failed(error) => error.fmt(f),
        }
    }
}

struct Leaves<'a> {
    records: &'a ConversationRecords,
    id: &'a ConversationId,
}

impl<'a> Leaves<'a> {
    fn begin(records: &'a ConversationRecords, id: &'a ConversationId) -> Self {
        records.with(id, |record| record.leaves = true);
        Self { records, id }
    }
}

impl Drop for Leaves<'_> {
    fn drop(&mut self) {
        self.records.with(self.id, |record| record.leaves = false);
    }
}

fn refused(error: impl Into<ConversationError>) -> NotLeft {
    NotLeft::Failed(error.into())
}

impl ConversationService {
    pub async fn may_move(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<(), NotLeft> {
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await
            .map_err(refused)?
            .ok_or_else(|| refused(ConversationError::NotFound))?;
        self.access().admit(&record, caller).map_err(refused)?;
        self.access()
            .admit_to(
                AccessAction::Move,
                &record,
                &caller.organization_id,
                &caller.principal_id,
            )
            .map_err(|denied| match denied.into() {
                ConversationError::Unavailable => refused(ConversationError::Unavailable),
                _ if record.made_for().is_some() => NotLeft::OfAnApp,
                error => NotLeft::Failed(error),
            })
    }

    pub fn may_move_unarrived(
        &self,
        id: &ConversationId,
        owner: &Owner,
        caller: &ConversationCaller,
    ) -> Result<bool, ConversationError> {
        let decision = self.inner.access_policy.evaluate(&AccessAsk {
            subject: AccessSubject::Person {
                organization: &caller.organization_id,
                principal: &caller.principal_id,
                app_namespace: &AppNamespace::DEFAULT,
            },
            action: AccessAction::Move,
            resource: AccessResource::unarrived(id, owner),
            held: None,
            request: RequestShape::default(),
            target: None,
        });
        match decision {
            AccessDecision::Allow { .. } => Ok(true),
            AccessDecision::Deny(AccessDenial::Unavailable) => Err(ConversationError::Unavailable),
            AccessDecision::Deny(_) => Ok(false),
        }
    }

    pub async fn may_leave(&self, id: &ConversationId) -> Result<(), NotLeft> {
        self.prepare_restored_history(id).await.map_err(refused)?;
        if self.leads_its_project(id).await.map_err(refused)? {
            return Err(NotLeft::OfItsProject);
        }
        let history = self.committed_history(id).await.map_err(refused)?;
        let is_beside = history
            .as_ref()
            .and_then(|history| history.snapshot())
            .is_some_and(|saved| {
                let mut handoffs = saved.handoffs.iter();
                handoffs.any(|one| matches!(one.kind, HandoffKind::Fork { side: true, .. }))
            });
        if is_beside {
            return Err(NotLeft::BesideAnother);
        }
        if self.has_threads_at_work(id).await {
            return Err(NotLeft::ThreadsAtWork);
        }
        if self.holds_work(id).await.map_err(refused)? {
            return Err(NotLeft::AtWork);
        }
        self.services_stay_still(id).await.map(drop)
    }

    async fn services_stay_still(&self, id: &ConversationId) -> Result<Option<Still>, NotLeft> {
        match &self.inner.chat_services {
            None => Ok(None),
            Some(services) => {
                let still = services.stays_still(id).await;
                still.map(Some).ok_or(NotLeft::ServicesRun)
            }
        }
    }

    pub async fn is_at_work(&self, id: &ConversationId) -> Result<bool, ConversationError> {
        Ok(self.has_threads_at_work(id).await || self.holds_work(id).await?)
    }

    async fn leads_its_project(&self, id: &ConversationId) -> Result<bool, ConversationError> {
        let (Some(store), Some(channel)) = (self.channel_store(), self.channel_id_of(id).await?)
        else {
            return Ok(false);
        };
        let project = store.get(&channel).await?;
        Ok(project.is_some_and(|project| project.coordinator_id() == *id))
    }

    pub async fn leave<T>(
        &self,
        id: &ConversationId,
        saved: impl Future<Output = Result<T, ConversationError>>,
    ) -> Result<T, NotLeft> {
        let _admission = self
            .admit()
            .await
            .map_err(|halt| NotLeft::Failed(halt.into()))?;
        let submissions = self.inner.records.mode_changes().lock(id).await;
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await
            .map_err(refused)?
            .ok_or_else(|| refused(ConversationError::NotFound))?;
        if record.deletion().is_some() {
            return Err(refused(ConversationError::Deleted));
        }
        if self.has_threads_at_work(id).await {
            return Err(NotLeft::ThreadsAtWork);
        }
        if self.owes_turns(id).await.map_err(refused)?
            || self.has_a_choice_pending(id).await.map_err(refused)?
        {
            return Err(NotLeft::AtWork);
        }
        let _leaves = Leaves::begin(&self.inner.records, id);
        let _still = self.services_stay_still(id).await?;
        let open = self.inner.conversations.lock().await.get(id).cloned();
        if let Some(slot) = open {
            let held = SelectionHeld::of_guard(&submissions);
            if !self.park_held(id, slot, ParkWhen::Leaves, held).await {
                return Err(NotLeft::AtWork);
            }
        }
        saved.await.map_err(NotLeft::Failed)
    }

    pub async fn halt(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<(), ConversationError> {
        let services = async {
            match &self.inner.chat_services {
                Some(services) => services.chat_left(id).await,
                None => Ok(()),
            }
        };
        let (work, services) = tokio::join!(self.halt_work(id, caller), services);
        work.and(services)
    }

    async fn halt_work(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<(), ConversationError> {
        let has_slot = self.inner.conversations.lock().await.contains_key(id);
        let is_open = has_slot || self.marked(id).is_some();
        if !is_open && !self.background_task_runs_for(id) {
            return Ok(());
        }
        let _admission = self.admit().await?;
        let actor = caller.actor()?;
        self.stop_conversation_work(caller, &actor, id).await
    }

    async fn has_a_choice_pending(&self, id: &ConversationId) -> Result<bool, ConversationError> {
        let metadata = &self.inner.metadata;
        Ok(metadata.pending_agent_switch(id).await?.is_some()
            || metadata.pending_model_change(id).await?.is_some()
            || metadata.pending_mode_change(id).await?.is_some())
    }

    pub(in crate::application::service) fn stays_for_now(
        &self,
        id: &ConversationId,
    ) -> Result<(), ConversationError> {
        let leaves = self
            .inner
            .records
            .read(id, |record| record.is_some_and(|record| record.leaves));
        if leaves {
            return Err(ConversationError::PlaceRefused(PlaceRefused(
                "this chat is on its way to another machine".into(),
            )));
        }
        Ok(())
    }
}
