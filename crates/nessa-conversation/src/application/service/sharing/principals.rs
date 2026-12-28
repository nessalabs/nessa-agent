use super::super::{ConversationCaller, ConversationError, ConversationService};
use crate::application::{load_conversation, RequestedConversation};
use crate::domain::ConversationRefusal;
use nessa_agent_ports::agent_execution::commands::CreationFailure;
use nessa_agent_ports::agent_execution::sessions::SessionSnapshot;
use nessa_artifacts::application::ChatArtifacts;
use nessa_auth_ports::application::ports::PortFuture;
use nessa_auth_ports::{domain::OrganizationId, domain::PrincipalId};
use nessa_conversation_core::ConversationId;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};
use tokio::sync::OwnedMutexGuard;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PrincipalUsage {
    pub kept: u64,
    pub busy: u64,
    pub creates: bool,
    pub starts_work: bool,
}

pub trait PrincipalAdmission: Send + Sync {
    fn governs(&self, principal: &PrincipalId) -> bool;
    fn admit<'a>(
        &'a self,
        caller: &'a ConversationCaller,
        usage: PrincipalUsage,
    ) -> PortFuture<'a, bool, ()>;
}

#[derive(Default)]
pub(in crate::application::service) struct Gate {
    fenced: bool,
    busy: HashSet<ConversationId>,
    seeded: bool,
}

type SharedGate = Arc<tokio::sync::Mutex<Gate>>;

#[derive(Default)]
pub(in crate::application::service) struct Principals {
    admission: std::sync::OnceLock<Arc<dyn PrincipalAdmission>>,
    gates: Mutex<HashMap<(OrganizationId, PrincipalId), SharedGate>>,
}

pub(in crate::application::service) struct Admitted {
    gate: OwnedMutexGuard<Gate>,
}

impl Admitted {
    pub(in crate::application::service) fn working(&mut self, conversation: &ConversationId) {
        self.gate.busy.insert(conversation.clone());
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PrincipalActivity {
    pub kept: u64,
    pub busy: u64,
}

pub struct Unfenced {
    _gate: tokio::sync::OwnedMutexGuard<Gate>,
}

impl ConversationService {
    pub fn bind_principal_admission(&self, admission: Arc<dyn PrincipalAdmission>) {
        assert!(
            self.inner
                .sharing
                .principals
                .admission
                .set(admission)
                .is_ok(),
            "admission wired once"
        );
    }

    async fn unfenced_gate(
        &self,
        caller: &ConversationCaller,
    ) -> Result<tokio::sync::OwnedMutexGuard<Gate>, ConversationError> {
        let gate = self
            .principal_gate(&caller.organization_id, &caller.principal_id)
            .lock_owned()
            .await;
        if gate.fenced {
            return Err(ConversationError::PrincipalFenced);
        }
        Ok(gate)
    }

    fn principal_gate(&self, organization: &OrganizationId, principal: &PrincipalId) -> SharedGate {
        let mut gates = self
            .inner
            .sharing
            .principals
            .gates
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        Arc::clone(
            gates
                .entry((organization.clone(), principal.clone()))
                .or_default(),
        )
    }

    pub(in crate::application::service) async fn admit_principal(
        &self,
        caller: &ConversationCaller,
        conversation: Option<&ConversationId>,
    ) -> Result<Option<Admitted>, ConversationError> {
        let Some(admission) = self.inner.sharing.principals.admission.get().cloned() else {
            return Ok(None);
        };
        if !admission.governs(&caller.principal_id) {
            return Ok(None);
        }
        let mut gate = self.unfenced_gate(caller).await?;
        let busy = self.settle_busy(&mut gate, caller).await?;
        let usage = PrincipalUsage {
            kept: match conversation {
                None => self.counted(caller).await?.len() as u64,
                Some(_) => 0,
            },
            busy: busy.len() as u64,
            creates: conversation.is_none(),
            starts_work: conversation.is_some_and(|id| !busy.contains(id)),
        };
        if !usage.creates && !usage.starts_work {
            return Ok(Some(Admitted { gate }));
        }
        match admission.admit(caller, usage).await {
            Ok(true) => Ok(Some(Admitted { gate })),
            Ok(false) => Err(ConversationError::PrincipalLimitReached),
            Err(()) => Err(ConversationError::Unavailable),
        }
    }

    async fn settle_busy(
        &self,
        gate: &mut Gate,
        caller: &ConversationCaller,
    ) -> Result<HashSet<ConversationId>, ConversationError> {
        if !gate.seeded {
            self.load_unfinished_marks().await?;
            gate.busy.extend(self.kept(caller).await?);
            gate.seeded = true;
        }
        gate.busy.extend(
            self.inner
                .metadata
                .of_app(&caller.organization_id, &caller.principal_id)
                .await?,
        );
        let mut busy = HashSet::new();
        for id in std::mem::take(&mut gate.busy) {
            if self.has_work(caller, &id).await {
                busy.insert(id);
            }
        }
        gate.busy.clone_from(&busy);
        Ok(busy)
    }

    async fn has_work(&self, caller: &ConversationCaller, id: &ConversationId) -> bool {
        if self.marked(id).is_some() || self.background_running_for(id) {
            return true;
        }
        if let Some(live) = self.live(id).await {
            if unsettled(live.agent.session().snapshot().await) {
                return true;
            }
        }
        !matches!(self.auto_pick_waiting(caller, id).await, Ok(None))
    }

    async fn auto_pick_waiting(
        &self,
        caller: &ConversationCaller,
        id: &ConversationId,
    ) -> Result<Option<String>, ConversationError> {
        let summaries = &self.inner.summaries;
        let Some(ask) = summaries
            .load(id)
            .await?
            .and_then(|summary| summary.ask().cloned())
        else {
            return Ok(None);
        };
        let Some(record) = load_conversation(self.inner.metadata.as_ref(), id).await? else {
            return Ok(None);
        };
        let paused = summaries
            .decisions(id)
            .await?
            .decisions
            .into_iter()
            .any(|decision| decision.ask.ask_id == ask.ask_id && decision.auto_pick_paused);
        let person = ConversationCaller {
            person: None,
            ..caller.clone()
        };
        Ok(self
            .auto_pick_due(&record, &ask, &person, paused)
            .await?
            .map(|_| ask.ask_id))
    }

    async fn kept(
        &self,
        caller: &ConversationCaller,
    ) -> Result<HashSet<ConversationId>, ConversationError> {
        Ok(self
            .inner
            .metadata
            .owned(&caller.owner())
            .await?
            .into_iter()
            .collect())
    }

    async fn counted(
        &self,
        caller: &ConversationCaller,
    ) -> Result<HashSet<ConversationId>, ConversationError> {
        let mut counted = self.kept(caller).await?;
        counted.extend(
            self.inner
                .metadata
                .of_app(&caller.organization_id, &caller.principal_id)
                .await?,
        );
        Ok(counted)
    }

    pub async fn principal_activity(
        &self,
        caller: &ConversationCaller,
    ) -> Result<PrincipalActivity, ConversationError> {
        let _admission = self.admit().await?;
        let mut gate = self
            .principal_gate(&caller.organization_id, &caller.principal_id)
            .lock_owned()
            .await;
        let busy = self.settle_busy(&mut gate, caller).await?;
        let own = self.counted(caller).await?;
        Ok(PrincipalActivity {
            kept: own.len() as u64,
            busy: busy.into_iter().filter(|id| own.contains(id)).count() as u64,
        })
    }

    pub async fn fence_principal(&self, caller: &ConversationCaller) {
        self.principal_gate(&caller.organization_id, &caller.principal_id)
            .lock()
            .await
            .fenced = true;
    }

    pub async fn unfenced(
        &self,
        caller: &ConversationCaller,
    ) -> Result<Unfenced, ConversationError> {
        self.unfenced_gate(caller)
            .await
            .map(|gate| Unfenced { _gate: gate })
    }

    pub async fn while_unfenced<T>(
        &self,
        caller: &ConversationCaller,
        work: impl std::future::Future<Output = T>,
    ) -> Result<T, ConversationError> {
        let gate = self.unfenced_gate(caller).await?;
        let answer = work.await;
        drop(gate);
        Ok(answer)
    }

    pub async fn create_then_while_unfenced<T>(
        &self,
        id: ConversationId,
        chat: ConversationCaller,
        requested: RequestedConversation,
        caller: &ConversationCaller,
        work: impl std::future::Future<Output = T>,
    ) -> Result<Result<T, ConversationError>, CreationFailure<ConversationError>> {
        let store = self
            .commands()
            .ok_or(CreationFailure::Target(ConversationError::Unavailable))?;
        self.create_command(store, id, chat, requested).await?;
        Ok(self.while_unfenced(caller, work).await)
    }

    pub async fn unfence_principal(&self, caller: &ConversationCaller) {
        self.principal_gate(&caller.organization_id, &caller.principal_id)
            .lock()
            .await
            .fenced = false;
    }

    pub async fn stop_principal(
        &self,
        caller: &ConversationCaller,
    ) -> Result<u64, ConversationError> {
        let actor = caller.actor()?;
        let busy = {
            let _admission = self.admit().await?;
            let mut gate = self
                .principal_gate(&caller.organization_id, &caller.principal_id)
                .lock_owned()
                .await;
            let busy = self.settle_busy(&mut gate, caller).await?;
            let own = self.counted(caller).await?;
            busy.into_iter()
                .filter(|id| own.contains(id))
                .collect::<Vec<_>>()
        };
        let mut stopped = 0;
        let mut failed = None;
        for id in busy {
            match self.stop_conversation_work(caller, &actor, &id).await {
                Ok(()) => stopped += 1,
                Err(error) => {
                    tracing::warn!(conversation = %id, ?error, "an app's conversation is not confirmed stopped");
                    failed.get_or_insert(ConversationError::Unavailable);
                }
            }
        }
        if let Some(error) = failed {
            return Err(error);
        }
        Ok(stopped)
    }

    async fn open_to_stop(
        &self,
        caller: &ConversationCaller,
        id: &ConversationId,
    ) -> Result<(), ConversationError> {
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        let opener = match self.access().admit(&record, caller) {
            Ok(()) => caller.clone(),
            Err(ConversationRefusal::Unavailable) => return Err(ConversationError::Unavailable),
            Err(ConversationRefusal::NotFound | ConversationRefusal::Deleted) => {
                ConversationCaller::owner_of(&record, &caller.surface_id, &caller.action_id)?
            }
        };
        self.resolve(id, &opener).await.map(|_| ())
    }

    pub(in crate::application::service) async fn stop_conversation_work(
        &self,
        caller: &ConversationCaller,
        actor: &nessa_agent_ports::agent_execution::permissions::ActionContext,
        id: &ConversationId,
    ) -> Result<(), ConversationError> {
        let opened = if self.live(id).await.is_none() && self.marked(id).is_some() {
            self.open_to_stop(caller, id).await
        } else {
            Ok(())
        };
        let close = async {
            match opened {
                Ok(()) => self
                    .stop_after_submissions(id, actor)
                    .await
                    .map_err(|_| ConversationError::Unavailable),
                Err(error) => Err(error),
            }
        };
        let commands = async {
            self.stop_conversation_commands(id, actor)
                .await
                .map_err(|_| ConversationError::Unavailable)
        };
        let (closed, commands) = tokio::join!(close, commands);
        let commands = commands.and(
            self.stop_conversation_commands(id, actor)
                .await
                .map_err(|_| ConversationError::Unavailable),
        );
        let asks = match self.auto_pick_waiting(caller, id).await {
            Ok(Some(ask)) => {
                let at = self.inner.clock.unix_milliseconds();
                let paused = self
                    .inner
                    .summaries
                    .pause_auto_pick(id, &ask, Some(at))
                    .await;
                if matches!(paused, Ok(true)) {
                    self.inner.live_changes.publish(id);
                    self.wake_auto_pick();
                    self.decision_traces()
                        .event(&self.telemetry(), &ask, "auto_pick_paused", at);
                }
                paused.map(|_| ())
            }
            Ok(None) => Ok(()),
            Err(error) => Err(error),
        };
        closed.and(commands).and(asks)
    }

    pub async fn delete_principal(
        &self,
        caller: &ConversationCaller,
    ) -> Result<u64, ConversationError> {
        let owned = {
            let _admission = self.admit().await?;
            let _gate = self
                .principal_gate(&caller.organization_id, &caller.principal_id)
                .lock_owned()
                .await;
            self.kept(caller).await?
        };
        let mut deleted = 0;
        for id in owned {
            match self
                .delete_with(id, caller.clone(), ChatArtifacts::Delete)
                .await
            {
                Ok(_) | Err(ConversationError::DeletionIncomplete(_)) => deleted += 1,
                Err(ConversationError::NotFound | ConversationError::Deleted) => {}
                Err(error) => return Err(error),
            }
        }
        self.delete_owned_artifacts(caller, &caller.owner()).await?;
        Ok(deleted)
    }
}

fn unsettled(snapshot: Option<SessionSnapshot>) -> bool {
    snapshot.is_some_and(|snapshot| {
        snapshot
            .invocations
            .iter()
            .any(|record| record.result.is_none())
    })
}
