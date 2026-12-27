//! Gateway ownership composition; ordinary turn Stop never ends these lifetimes.
//!
//! Ordering: thread admission -> verify exact source -> coordinator reservation
//! -> prepare ordinary conversation -> install existing gate -> Ready. Stop uses
//! the same admission boundary when capturing its exact execution selection.

use super::super::super::environment::AgentEnd;
use super::super::super::AgentToolSource;
use super::super::sending::mutation::SubmittedCommand;
use super::super::{
    conversation_session, initiator_of, ConfirmedClose, ConversationCaller, ConversationError,
    ConversationId, ConversationService, Inner, RequestedAgent, RequestedConversation, StopBy,
    SubmissionMode, SubmittedMessage,
};
use crate::domain::ChannelId;
use async_trait::async_trait;
use nessa_agent_domain::agent_execution::executions::{ExecutionId, Initiation};
use nessa_agent_domain::agent_execution::leases::{LeaseCleanup, LeaseEndCause, LeasePhase};
use nessa_agent_domain::agent_execution::subagents::{
    AgentLifetimeId, ApprovalPolicy, EvidenceFact, HostActor, Initiator, KnownMilestone,
    LifetimeCause, LifetimeState, OwnershipError, OwnershipSnapshot, PhysicalFact, PolicyRead,
    SpawnBinding, SpawnOrigin, SpawnProgress, SpawnRequestId, TaskReceiptId, MAX_READ_PAGE,
};
use nessa_agent_domain::model_metadata::value_objects::EffortLevel;
use nessa_agent_engine::agent_execution::subagents::{
    CloseCommand, OwnershipCoordinator, SpawnCommand,
};
use nessa_agent_engine::handles::{Agent, AgentParts};
use nessa_agent_ports::agent_execution::agents::{owed_turn_ids, OwnedLifetime};
use nessa_agent_ports::agent_execution::commands::{
    CreationFailure, CreationReceipt, CreationStorage, CreationTaskFault, MutationFailure,
};
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_agent_ports::agent_execution::sessions::CommittedViewState;
use nessa_agent_ports::agent_execution::subagents::{
    BindResourcesRefusal, ChildFactory, ChildResources, InitialSubmit, OwnershipFailure,
    PortFailure, PrepareFailure, PrepareRequest, PreparedChild, ResourceReport,
};
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_session_view::domain::ConversationApprovalMode;
use nessa_types::agents::AgentId;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::sync::{Arc, Weak};
use std::time::Duration;
use tokio::sync::OwnedMutexGuard;

pub(in crate::application::service) struct Ownership {
    pub coordinator: OwnershipCoordinator,
    pub cascade: bool,
    /// How many threads one agent may have at work at once; `None` bounds
    /// none (`subagents.maxLiveThreads`, 0 or absent).
    pub live_threads: Option<usize>,
    /// Threads an agent made in this run and has not yet sent a message:
    /// at work for the bound, though their agent is not open yet.
    pub unstarted: std::sync::Mutex<std::collections::HashSet<ConversationId>>,
}

const AGENT_THREAD_ADMISSION_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

impl Ownership {
    fn unstarted(&self) -> std::sync::MutexGuard<'_, std::collections::HashSet<ConversationId>> {
        self.unstarted
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// The factory's existing transfer slot retains the actual cleanup capability
/// acquired by creation, separately from its not-yet-installed lifetime gate.
pub(in crate::application::service) struct PendingPreparation {
    gate: Arc<dyn OwnedLifetime>,
    resources: Option<PreparationResources>,
}

struct PreparationResources {
    resources: Arc<dyn ChildResources>,
    opening: Arc<super::super::Slot>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Preparation {
    organization: String,
    principal: String,
    surface: String,
    action: String,
    agent: Option<String>,
    model: Option<String>,
    environment: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    channel: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    access: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    effort: Option<String>,
}
impl Preparation {
    fn caller(&self) -> Result<ConversationCaller, ConversationError> {
        Ok(ConversationCaller {
            organization_id: OrganizationId::new(&self.organization)
                .map_err(|_| ConversationError::InvalidInput)?,
            principal_id: PrincipalId::new(&self.principal)
                .map_err(|_| ConversationError::InvalidInput)?,
            surface_id: self.surface.clone(),
            action_id: self.action.clone(),
            person: None,
        })
    }
    fn requested(
        &self,
        approval_mode: Option<ConversationApprovalMode>,
    ) -> Result<RequestedConversation, ConversationError> {
        Ok(RequestedConversation {
            agent: self
                .agent
                .as_deref()
                .and_then(AgentId::parse)
                .map(RequestedAgent::Known),
            model: self.model.clone(),
            approval_mode,
            environment: self.environment.clone(),
            channel: self
                .channel
                .as_deref()
                .map(ChannelId::new)
                .transpose()
                .map_err(|_| ConversationError::InvalidInput)?,
            begun_by: None,
            fork: false,
            effort: self
                .effort
                .clone()
                .map(EffortLevel::new)
                .transpose()
                .map_err(|_| ConversationError::InvalidInput)?,
        })
    }
}

impl ConversationService {
    /// Prepare-only ordinary creation adapter for the existing SDK coordinator.
    /// It holds no strong service reference, and dispatches no model turn.
    pub fn owned_thread_factory(&self) -> Arc<dyn ChildFactory> {
        Arc::new(Factory {
            service: Arc::downgrade(&self.inner),
        })
    }

    /// Install the namespace's acknowledged graph and immutable Stop policy.
    /// Composition restores the coordinator before admitting conversation tools.
    pub fn bind_owned_threads(
        &self,
        coordinator: OwnershipCoordinator,
        cascade: bool,
    ) -> Result<(), ConversationError> {
        self.bind_owned_threads_bounded(coordinator, cascade, None)
    }

    /// As [`Self::bind_owned_threads`], letting one agent have at most
    /// `live_threads` of its threads at work at once (`None`: no bound).
    pub fn bind_owned_threads_bounded(
        &self,
        coordinator: OwnershipCoordinator,
        cascade: bool,
        live_threads: Option<usize>,
    ) -> Result<(), ConversationError> {
        self.inner
            .ownership
            .set(Ownership {
                coordinator,
                cascade,
                live_threads,
                unstarted: std::sync::Mutex::default(),
            })
            .map_err(|_| ConversationError::RequestConflict)
    }

    pub async fn create_owned_thread(
        &self,
        source: AgentToolSource,
        id: ConversationId,
        requested: RequestedConversation,
    ) -> Result<CreationReceipt, CreationFailure<ConversationError>> {
        let caller = source.caller();
        if requested.channel.is_some() {
            return Err(CreationFailure::Target(ConversationError::InvalidInput));
        }
        let access = requested.approval_mode;
        let agent = match requested.agent {
            None => None,
            Some(RequestedAgent::Known(agent)) => Some(agent.name().to_owned()),
            Some(RequestedAgent::Unknown) => {
                return Err(CreationFailure::Target(ConversationError::AgentUnsupported))
            }
        };
        let preparation = Preparation {
            organization: caller.organization_id.as_str().into(),
            principal: caller.principal_id.as_str().into(),
            surface: caller.surface_id.clone(),
            action: caller.action_id.clone(),
            agent,
            model: requested.model,
            environment: requested.environment,
            channel: None,
            access: access.map(|mode| mode.as_str().to_owned()),
            effort: requested.effort.map(|level| level.as_str().to_owned()),
        };
        let service = self.clone();
        let made = id.clone();
        let parent = source.conversation().clone();
        let asking = caller.clone();
        let thread = made.clone();
        let ((receipt, replay), inherited) = nessa_telemetry::spawn(async move {
            let asked_by = parent.clone();
            service
                .place_owned_thread(
                    &parent,
                    &id,
                    &caller,
                    preparation.environment.as_deref(),
                    preparation.agent.as_deref(),
                )
                .await
                .map_err(CreationFailure::Target)?;
            let prepared = match service
                .prepare_owned_thread(source, id, caller, preparation, access)
                .await
            {
                Ok(prepared) => prepared,
                Err(failure) => {
                    service.withdraw_place(&asked_by, &thread, &asking).await;
                    return Err(failure);
                }
            };
            let inherited = service.inherit_profile(&asking, &parent, &thread).await;
            Ok::<_, CreationFailure<ConversationError>>((prepared, inherited))
        })
        .await
        .map_err(|error| CreationFailure::TaskFault(CreationTaskFault::from_join_error(error)))??;
        if let Some(ownership) = self.inner.ownership.get() {
            if ownership.live_threads.is_some() && !replay {
                ownership.unstarted().insert(made);
            }
        }
        inherited.map_err(CreationFailure::Target)?;
        Ok(receipt)
    }

    async fn place_owned_thread(
        &self,
        parent: &ConversationId,
        id: &ConversationId,
        caller: &ConversationCaller,
        place: Option<&str>,
        agent: Option<&str>,
    ) -> Result<(), ConversationError> {
        let Some(place) = place.filter(|place| *place != "here") else {
            return Ok(());
        };
        let (principal, surface) = (caller.principal_id.as_str(), &caller.surface_id);
        if self.creation_spawned(principal, surface, &caller.action_id) {
            return Ok(());
        }
        let (channel, _) = self.thread_start(parent).await?;
        let channel = self.channel_for_creation(caller, channel.as_ref()).await?;
        let agent = agent.map(|name| AgentId::parse(name).ok_or(ConversationError::InvalidInput));
        let agent = self.agent_to_start(agent.transpose()?, channel.as_ref())?;
        self.place_on_a_machine(id, place, channel.as_ref(), agent, caller)
            .await
            .map(drop)
    }

    async fn withdraw_place(
        &self,
        parent: &ConversationId,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) {
        let Some(machines) = self.inner.environment.other_machines() else {
            return;
        };
        let Ok(_admission) = self.agent_thread_admission(&[parent]).await else {
            return;
        };
        let (principal, surface) = (caller.principal_id.as_str(), &caller.surface_id);
        if !self.creation_spawned(principal, surface, &caller.action_id) {
            machines.withdraw(id).await;
        }
    }

    fn thread_family(&self, id: &ConversationId) -> ConversationId {
        self.inner
            .ownership
            .get()
            .map(|ownership| {
                ownership
                    .coordinator
                    .root_session(&conversation_session(id))
            })
            .and_then(|root| ConversationId::new(root.as_str()).ok())
            .unwrap_or_else(|| id.clone())
    }

    pub(in crate::application::service) async fn thread_admission(
        &self,
        id: &ConversationId,
    ) -> OwnedMutexGuard<()> {
        let family = self.thread_family(id);
        self.inner.records.thread_families().lock(&family).await
    }

    async fn agent_thread_admission(
        &self,
        chats: &[&ConversationId],
    ) -> Result<Vec<OwnedMutexGuard<()>>, ConversationError> {
        let families: BTreeMap<String, ConversationId> = chats
            .iter()
            .map(|id| self.thread_family(id))
            .map(|family| (family.to_string(), family))
            .collect();
        nessa_timer::clock::timeout(AGENT_THREAD_ADMISSION_WAIT, async {
            let mut held = Vec::with_capacity(families.len());
            for family in families.values() {
                held.push(self.inner.records.thread_families().lock(family).await);
            }
            held
        })
        .await
        .map_err(|_| ConversationError::Unavailable)
    }

    async fn prepare_owned_thread(
        &self,
        source: AgentToolSource,
        id: ConversationId,
        caller: ConversationCaller,
        preparation: Preparation,
        access: Option<ConversationApprovalMode>,
    ) -> Result<(CreationReceipt, bool), CreationFailure<ConversationError>> {
        let _admission = self
            .agent_thread_admission(&[source.conversation()])
            .await
            .map_err(CreationFailure::Target)?;
        let ownership = self
            .inner
            .ownership
            .get()
            .ok_or(CreationFailure::Target(ConversationError::Unavailable))?;
        let parent = self
            .resolve(source.conversation(), &caller)
            .await
            .map_err(CreationFailure::Target)?;
        if parent.agent.state().running().map(ExecutionId::as_str) != Some(source.execution()) {
            return Err(CreationFailure::Target(ConversationError::Unavailable));
        }
        if self
            .captured_stop_actor(source.conversation(), source.execution(), &caller)
            .await
            .map_err(CreationFailure::Target)?
            .is_some()
        {
            return Err(CreationFailure::Target(ConversationError::Unavailable));
        }
        let (channel, preset) = self
            .thread_start(source.conversation())
            .await
            .map_err(CreationFailure::Target)?;
        let approval_mode = access.or(preset);
        let preparation = Preparation {
            channel: channel.map(|channel| channel.as_str().to_owned()),
            ..preparation
        };
        let session = conversation_session(source.conversation());
        let lifetime = ownership
            .coordinator
            .active_lifetime_for_session(&session)
            .ok_or(CreationFailure::Target(ConversationError::Unavailable))?;
        // Counted under the thread admission lock, so two creations at once
        // cannot both take the last place.
        let replay = self.creation_spawned(
            caller.principal_id.as_str(),
            &caller.surface_id,
            &caller.action_id,
        );
        if let (Some(limit), false) = (ownership.live_threads, replay) {
            if self.threads_at_work(ownership, &lifetime, limit).await >= limit {
                return Err(CreationFailure::Target(ConversationError::ThreadLimit));
            }
        }
        let description = serde_json::to_string(&preparation)
            .map_err(|_| CreationFailure::Target(ConversationError::InvalidInput))?;
        let request = creation_request(
            caller.principal_id.as_str(),
            &caller.surface_id,
            &caller.action_id,
        );
        // This is the ordinary creation policy, not inherited authority.
        let policy = creation_policy(approval_mode);
        let prepared = ownership
            .coordinator
            .prepare_child(
                SpawnCommand {
                    parent: lifetime,
                    request_id: request,
                    task: description,
                    policy: PolicyRead::Committed(policy),
                    child_supports_policy: true,
                    model: None,
                    origin: SpawnOrigin::Execution {
                        execution: ExecutionId::new(source.execution()).map_err(|_| {
                            CreationFailure::Target(ConversationError::InvalidInput)
                        })?,
                        tool: None,
                    },
                },
                conversation_session(&id),
            )
            .await
            .map_err(|failure| match failure {
                OwnershipFailure::Domain(OwnershipError::RequestConflict) => {
                    CreationFailure::Conflict
                }
                _ => CreationFailure::Target(ConversationError::Unavailable),
            })?;
        if prepared.progress != SpawnProgress::Ready
            || ownership.coordinator.lifetime_state(&prepared.child) != Some(LifetimeState::Open)
        {
            return Err(CreationFailure::Target(ConversationError::Unavailable));
        }
        let storage = self
            .commands()
            .ok_or(CreationFailure::Target(ConversationError::Unavailable))?;
        let binding = ownership
            .coordinator
            .spawn_binding_for_lifetime(&prepared.child)
            .ok_or(CreationFailure::Target(ConversationError::Unavailable))?;
        let receipt = self
            .lookup_child_creation(storage, id, caller, binding.task_digest)
            .await?
            .ok_or(CreationFailure::Target(ConversationError::Unavailable))?;
        Ok((receipt, replay))
    }

    /// Rebind acknowledged cleanup adapters, then retry retained close owners.
    /// Resume may have completed an empty-adapter generation before this bind.
    /// Every retry joins the saved operation, cause and initiator.
    pub async fn recover_owned_threads(
        &self,
        snapshot: &OwnershipSnapshot,
    ) -> Result<usize, ConversationError> {
        let Some(ownership) = self.inner.ownership.get() else {
            return Ok(0);
        };
        for row in &snapshot.lifetimes {
            let id = ConversationId::new(row.session_id.as_str())
                .map_err(|_| ConversationError::InvalidInput)?;
            match self.confirm_child_creation(&id, &row.lifetime_id).await {
                Ok(true) => {}
                Ok(false) => {
                    if let Some(binding) = ownership
                        .coordinator
                        .spawn_binding_for_lifetime(&row.lifetime_id)
                    {
                        // A completed absence already belongs to the graph.
                        // Only an unsettled reservation needs command discovery.
                        if !matches!(
                            ownership.coordinator.spawn_progress(&binding.request_id),
                            Some(
                                SpawnProgress::Unconfirmed {
                                    known: KnownMilestone::Reserved
                                } | SpawnProgress::Draining {
                                    known: KnownMilestone::Reserved
                                }
                            )
                        ) {
                            continue;
                        }
                        if let Some(original_command) =
                            self.unstarted_child_creation(&id, &binding).await?
                        {
                            ownership
                                .coordinator
                                .reject_unstarted_preparation(&binding.request_id, &row.lifetime_id)
                                .await
                                .map_err(|_| ConversationError::Unavailable)?;
                            drop(original_command);
                        }
                    }
                    continue;
                }
                Err(ConversationError::Unavailable) => {
                    // Attempted does not prove acquisition. Keep the original
                    // lifetime unsettled without binding an inferred owner or
                    // preventing unrelated conversations from starting.
                    tracing::warn!(conversation_id = %id, "restored child creation remains unconfirmed; cleanup owner was not rebound");
                    continue;
                }
                Err(error) => return Err(error),
            }
            let resources = Arc::new(Resources {
                service: Arc::downgrade(&self.inner),
                id,
                acquisition: None,
                history: tokio::sync::Mutex::new(None),
                lifetime: row.lifetime_id.clone(),
            });
            let _ = if row.state == LifetimeState::Closing {
                ownership
                    .coordinator
                    .restore_closing_resources(row.lifetime_id.clone(), resources)
            } else {
                ownership
                    .coordinator
                    .bind_resources(row.lifetime_id.clone(), resources)
            };
        }
        let mut attempted = 0;
        for row in &snapshot.lifetimes {
            if row.state == LifetimeState::Closing && row.cascaded_from.is_none() {
                let (Some(cause), Some(initiator)) = (row.cause.clone(), row.initiator.clone())
                else {
                    return Err(ConversationError::Unavailable);
                };
                attempted += 1;
                if let Err(error) = ownership
                    .coordinator
                    .end_lifetime(CloseCommand {
                        lifetime: row.lifetime_id.clone(),
                        cause,
                        initiator,
                        external_attachment: false,
                        timeout: Some(Duration::from_secs(5)),
                    })
                    .await
                {
                    tracing::warn!(lifetime_id = %row.lifetime_id.as_str(), %error, "restored ownership cleanup remains unconfirmed");
                }
                continue;
            }
            let id = ConversationId::new(row.session_id.as_str())
                .map_err(|_| ConversationError::InvalidInput)?;
            let Some(record) =
                super::super::load_conversation(self.inner.metadata.as_ref(), &id).await?
            else {
                continue;
            };
            if let Some(deletion) = record.deletion().filter(|deletion| deletion.erased()) {
                attempted += 1;
                let actor = super::super::deletion_actor(deletion)?;
                if let Err(error) = self.end_deleted_ownership(&id, &actor).await {
                    tracing::warn!(conversation_id = %id, %error, "deleted ownership cleanup remains unconfirmed");
                }
            }
        }
        Ok(attempted)
    }

    pub(in crate::application::service) async fn end_deleted_ownership(
        &self,
        id: &ConversationId,
        actor: &ActionContext,
    ) -> Result<(), ConversationError> {
        let Some(ownership) = self.inner.ownership.get() else {
            return Ok(());
        };
        let Some(lifetime) = ownership
            .coordinator
            .active_lifetime_for_session(&conversation_session(id))
        else {
            return Ok(());
        };
        if !self.confirm_child_creation(id, &lifetime).await? {
            return Err(ConversationError::Unavailable);
        }
        let resources = Arc::new(Resources {
            service: Arc::downgrade(&self.inner),
            id: id.clone(),
            acquisition: None,
            history: tokio::sync::Mutex::new(None),
            lifetime: lifetime.clone(),
        });
        let _ = ownership
            .coordinator
            .bind_resources(lifetime.clone(), resources);
        ownership
            .coordinator
            .end_lifetime(CloseCommand {
                lifetime,
                cause: LifetimeCause::Deletion,
                initiator: Initiator::Host(
                    HostActor::new(actor.principal_id(), actor.surface_id(), actor.request_id())
                        .map_err(|_| ConversationError::InvalidInput)?,
                ),
                external_attachment: false,
                timeout: Some(Duration::from_secs(5)),
            })
            .await
            .map_err(|_| ConversationError::Unavailable)
    }

    async fn cold_owned_resources(
        &self,
        id: &ConversationId,
        acquisition: Option<&super::super::OpeningResources>,
    ) -> ResourceReport {
        let unknown = ResourceReport {
            physical: PhysicalFact::Failed,
            evidence: EvidenceFact::Pending,
        };
        let Ok(committed) = self.committed_if_present_with_order(id).await else {
            return unknown;
        };
        let Some((committed, _)) = committed else {
            // No persisted attachment history exists. Only this exact completed
            // opening can establish non-acquisition; a missing Slot cannot.
            return if match acquisition {
                Some(owner) => owner.released(self.inner.deletion_budgets.stop).await,
                None => false,
            } {
                ResourceReport {
                    physical: PhysicalFact::Released,
                    evidence: EvidenceFact::Acknowledged,
                }
            } else {
                unknown
            };
        };
        if matches!(
            committed.state(),
            CommittedViewState::Complete | CommittedViewState::CompleteEmpty
        ) && committed
            .snapshot()
            .is_none_or(|snapshot| snapshot.lease.is_none())
            && match acquisition {
                Some(owner) => owner.released(self.inner.deletion_budgets.stop).await,
                None => false,
            }
        {
            return ResourceReport {
                physical: PhysicalFact::Released,
                evidence: EvidenceFact::Acknowledged,
            };
        }
        let Some(lease) = committed
            .snapshot()
            .and_then(|snapshot| snapshot.lease.as_ref())
            .and_then(|current| current.held())
        else {
            return unknown;
        };

        let known = match lease.phase() {
            LeasePhase::Ended { cleanup, .. } => Some(cleanup),
            LeasePhase::Interrupted {
                late_cleanup: Some(cleanup),
                ..
            } => Some(cleanup),
            _ => {
                let Ok(environment) = self.inner.environment.for_lease(id, None).await else {
                    return unknown;
                };
                if environment.declaration().environment != lease.terms().environment {
                    return unknown;
                }
                environment.account(lease.id()).await
            }
        };
        if matches!(known, Some(LeaseCleanup::Confirmed { .. })) {
            // The existing environment/lease owner confirms this exact process
            // tree. The coordinator durably records the resource observation.
            ResourceReport {
                physical: PhysicalFact::Released,
                evidence: EvidenceFact::Acknowledged,
            }
        } else {
            // NotHeld only says the environment currently holds nothing; it is
            // not proof that a process from an earlier connection was reaped.
            unknown
        }
    }

    pub(in crate::application::service) async fn ownership_gate(
        &self,
        id: &ConversationId,
        actor: &ActionContext,
        acquisition: Option<Arc<super::super::OpeningResources>>,
    ) -> Result<Option<Arc<dyn OwnedLifetime>>, ConversationError> {
        let Some(ownership) = self.inner.ownership.get() else {
            return Ok(None);
        };
        let session = conversation_session(id);
        let coordinator = &ownership.coordinator;
        // A pending gate belongs to the creation's original metadata, not to
        // another opener that happens to name the same reserved session.
        if let Some(lifetime) = coordinator
            .active_lifetime_for_session(&session)
            .or_else(|| coordinator.child_lifetime_for_session(&session))
        {
            if let Some(binding) = coordinator.spawn_binding_for_lifetime(&lifetime) {
                if self.child_creation_caller(id, &binding).await?.is_none() {
                    return Err(ConversationError::Unavailable);
                }
            }
        }
        if coordinator.active_lifetime_for_session(&session).is_none()
            && coordinator.child_lifetime_for_session(&session).is_some()
        {
            return Err(ConversationError::Unavailable);
        }
        let lifetime = match coordinator.active_lifetime_for_session(&session) {
            Some(id) => id,
            None => coordinator
                .open_root(
                    session,
                    Initiator::Host(
                        HostActor::new(
                            actor.principal_id(),
                            actor.surface_id(),
                            actor.request_id(),
                        )
                        .map_err(|_| ConversationError::InvalidInput)?,
                    ),
                )
                .await
                .map_err(|_| ConversationError::Unavailable)?,
        };
        // A restored lifetime's cleanup adapter must be rebound before attachment.
        // Reopening does not replay its child factory or initial submission.
        if coordinator.spawn_binding_for_lifetime(&lifetime).is_some() {
            // Factory success or composition recovery supplied this adapter
            // from the original child receipt. A cold submit may already hold
            // the principal command lease, so consume that prior transfer.
            if !coordinator.has_bound_resources(&lifetime) {
                return Err(ConversationError::Unavailable);
            }
            return coordinator
                .participation(&lifetime)
                .map(Some)
                .ok_or(ConversationError::Unavailable);
        }
        let resources = Arc::new(Resources {
            service: Arc::downgrade(&self.inner),
            id: id.clone(),
            acquisition,
            history: tokio::sync::Mutex::new(None),
            lifetime: lifetime.clone(),
        });
        match coordinator.bind_resources(lifetime.clone(), resources) {
            Ok(()) => {}
            Err(failure) if failure.reason == BindResourcesRefusal::AlreadyBound => {}
            Err(_) => return Err(ConversationError::Unavailable),
        }
        coordinator
            .participation(&lifetime)
            .map(Some)
            .ok_or(ConversationError::Unavailable)
    }

    /// Called only by the strict new-target creation owner after acknowledged
    /// Created, audit and capacity checks, while inserting its vacant live slot.
    /// Reads only the existing graph and pending transfer, without repository
    /// or audit I/O. The factory retains the actual acquisition through its
    /// existing PrepareFailure/PreparedChild resource transfer.
    pub(in crate::application::service) async fn claim_owned_preparation(
        &self,
        id: &ConversationId,
        actor: &ActionContext,
        opening: Arc<super::super::Slot>,
    ) -> Result<Option<Arc<dyn OwnedLifetime>>, ConversationError> {
        let Some(ownership) = self.inner.ownership.get() else {
            return Ok(None);
        };
        let session = conversation_session(id);
        let lifetime = ownership
            .coordinator
            .active_lifetime_for_session(&session)
            .ok_or(ConversationError::Unavailable)?;
        let binding = ownership
            .coordinator
            .spawn_binding_for_lifetime(&lifetime)
            .ok_or(ConversationError::Unavailable)?;
        if binding.request_id
            != creation_request(actor.principal_id(), actor.surface_id(), actor.request_id())
        {
            return Err(ConversationError::Unavailable);
        }
        let mut preparations = self.inner.creating.ownership_preparations.lock().await;
        let preparation = preparations
            .get_mut(&session)
            .ok_or(ConversationError::Unavailable)?;
        if preparation.resources.is_some() {
            return Err(ConversationError::RequestConflict);
        }
        preparation.resources = Some(PreparationResources {
            resources: Arc::new(Resources {
                service: Arc::downgrade(&self.inner),
                id: id.clone(),
                acquisition: Some(opening.acquisition.clone()),
                history: tokio::sync::Mutex::new(None),
                lifetime: lifetime.clone(),
            }),
            opening,
        });
        Ok(Some(preparation.gate.clone()))
    }

    async fn child_creation_caller(
        &self,
        id: &ConversationId,
        binding: &SpawnBinding,
    ) -> Result<Option<ConversationCaller>, ConversationError> {
        let Some(record) =
            super::super::load_conversation(self.inner.metadata.as_ref(), id).await?
        else {
            return Ok(None);
        };
        let person = record.creation().creator();
        if creation_request(
            person.as_str(),
            record.creation().surface(),
            record.creation().action(),
        ) != binding.request_id
        {
            return Ok(None);
        }
        let parent = ConversationId::new(binding.parent_session.as_str())
            .map_err(|_| ConversationError::InvalidInput)?;
        let Some(parent) =
            super::super::load_conversation(self.inner.metadata.as_ref(), &parent).await?
        else {
            return Ok(None);
        };
        if record.organization() != parent.organization() {
            return Ok(None);
        }
        ConversationCaller::owner_of(
            &record,
            record.creation().surface(),
            record.creation().action(),
        )
        .map(Some)
    }

    /// Resource adapters are bound only from the original child command and
    /// immutable metadata origin. A cached slot alone belongs to no new attempt.
    async fn confirm_child_creation(
        &self,
        id: &ConversationId,
        lifetime: &AgentLifetimeId,
    ) -> Result<bool, ConversationError> {
        let Some(ownership) = self.inner.ownership.get() else {
            return Ok(false);
        };
        let Some(binding) = ownership.coordinator.spawn_binding_for_lifetime(lifetime) else {
            return Ok(true); // An existing root has no child creation command.
        };
        let Some(caller) = self.child_creation_caller(id, &binding).await? else {
            return Ok(false);
        };
        let storage = self.commands().ok_or(ConversationError::Unavailable)?;
        self.has_child_creation_receipt(storage, id, &caller, &binding.task_digest)
            .await
    }
}

struct Factory {
    service: Weak<Inner>,
}
#[async_trait]
impl ChildFactory for Factory {
    async fn prepare(&self, request: PrepareRequest) -> Result<PreparedChild, PrepareFailure> {
        let refused = || PrepareFailure {
            failure: PortFailure::Rejected,
            cleanup: None,
        };
        let inner = self.service.upgrade().ok_or_else(refused)?;
        let service = ConversationService { inner };
        let Some(ownership) = service.inner.ownership.get() else {
            return Err(refused());
        };
        if ownership
            .coordinator
            .lifetime_state(&request.child)
            .is_none()
            || request.model.is_some()
        {
            return Err(refused());
        }
        let preparation: Preparation =
            serde_json::from_str(&request.task).map_err(|_| refused())?;
        if preparation
            .agent
            .as_deref()
            .is_some_and(|name| AgentId::parse(name).is_none())
        {
            return Err(refused());
        }
        let caller = preparation.caller().map_err(|_| refused())?;
        let id = ConversationId::new(request.session.as_str()).map_err(|_| refused())?;
        let storage = service.commands().ok_or_else(refused)?;
        let binding = ownership
            .coordinator
            .spawn_binding_for_lifetime(&request.child)
            .filter(|binding| binding.request_id == request.request)
            .ok_or_else(refused)?;
        // The coordinator owns the admission snapshot. A retry can arrive after
        // the parent's current preset changes; restoring this preparation must
        // use that original binding, not recapture the current preset.
        let approval_mode =
            ConversationApprovalMode::parse(binding.policy.mode()).ok_or_else(refused)?;
        if request.policy != binding.policy
            || binding.policy != creation_policy(Some(approval_mode))
        {
            return Err(refused());
        }
        let requested = preparation
            .requested(Some(approval_mode))
            .map_err(|_| refused())?;
        service
            .inner
            .creating
            .ownership_preparations
            .lock()
            .await
            .insert(
                request.session.clone(),
                PendingPreparation {
                    gate: request.owned_lifetime,
                    resources: None,
                },
            );
        let result = service
            .create_child_command(storage, id.clone(), caller, requested, binding.task_digest)
            .await;
        let resources = service
            .inner
            .creating
            .ownership_preparations
            .lock()
            .await
            .remove(&request.session)
            .and_then(|preparation| preparation.resources);
        if result.is_err() {
            return Err(match resources {
                Some(held)
                    if held.opening.value.get().is_some_and(|result| {
                        result.as_ref().is_err_and(|failure| !failure.holds)
                    }) =>
                {
                    PrepareFailure {
                        failure: PortFailure::Rejected,
                        cleanup: Some(held.resources),
                    }
                }
                Some(held) => PrepareFailure {
                    failure: PortFailure::Uncertain,
                    cleanup: Some(held.resources),
                },
                None => refused(),
            });
        }
        let resources = resources.ok_or(PrepareFailure {
            failure: PortFailure::Uncertain,
            cleanup: None,
        })?;
        Ok(PreparedChild {
            resources: resources.resources,
            submit: Arc::new(NoInitialTurn),
        })
    }
}
struct NoInitialTurn;
#[async_trait]
impl InitialSubmit for NoInitialTurn {
    async fn submit(&self, _: &str, _: &SpawnRequestId) -> Result<TaskReceiptId, PortFailure> {
        Err(PortFailure::Rejected)
    }
}
struct Resources {
    service: Weak<Inner>,
    id: ConversationId,
    acquisition: Option<Arc<super::super::OpeningResources>>,
    // The existing resource adapter retains the SDK writer across failed receipts.
    history: tokio::sync::Mutex<Option<Agent>>,
    lifetime: AgentLifetimeId,
}
#[async_trait]
impl ChildResources for Resources {
    async fn close(&self, _: &LifetimeCause, initiator: &Initiator) -> ResourceReport {
        let failed = ResourceReport {
            physical: PhysicalFact::Failed,
            evidence: EvidenceFact::Pending,
        };
        let Some(inner) = self.service.upgrade() else {
            return failed;
        };
        let service = ConversationService { inner };
        // Erasure is an independent acknowledged owner. Its intent can hand
        // the writer over, but only its completed tombstone acknowledges that
        // obligation; ordinary SDK/lease cleanup must still run meanwhile.
        let awaiting_erasure = match super::super::load_conversation(
            service.inner.metadata.as_ref(),
            &self.id,
        )
        .await
        {
            Ok(Some(record)) => match record.deletion() {
                Some(deletion) if deletion.erased() => {
                    return ResourceReport {
                        physical: PhysicalFact::Released,
                        evidence: EvidenceFact::Acknowledged,
                    }
                }
                Some(_) => true,
                None => false,
            },
            _ => false,
        };
        let report = self.close_acquired(&service, initiator).await;
        if awaiting_erasure {
            ResourceReport {
                physical: report.physical,
                evidence: EvidenceFact::Pending,
            }
        } else {
            report
        }
    }
}
impl Resources {
    async fn sdk_cleanup_acknowledged(
        &self,
        service: &ConversationService,
        acquisition: Option<&super::super::OpeningResources>,
    ) -> Result<bool, ConversationError> {
        let Some(scope) = service
            .inner
            .ownership
            .get()
            .and_then(|ownership| ownership.coordinator.cleanup_scope(&self.lifetime))
        else {
            return Ok(false);
        };
        if scope.session() != &conversation_session(&self.id) {
            return Ok(false);
        }
        let committed = service
            .inner
            .storage
            .read_committed(conversation_session(&self.id))
            .await?;
        let certified = committed.as_ref().is_none_or(|session| {
            matches!(
                session.state(),
                CommittedViewState::Complete | CommittedViewState::CompleteEmpty
            )
        });
        if !certified {
            return Ok(false);
        }
        let current = committed
            .as_ref()
            .and_then(|session| session.snapshot())
            .and_then(|snapshot| snapshot.lease.as_ref())
            .and_then(|lease| lease.held())
            .map(|lease| lease.id());
        if let Some(owner) = acquisition {
            if owner.sdk_never_started_for(current)
                && owner.released(service.inner.deletion_budgets.stop).await
            {
                return Ok(true);
            }
        }
        Ok(committed.as_ref().is_some_and(|session| {
            matches!(
                session.state(),
                CommittedViewState::Complete | CommittedViewState::CompleteEmpty
            ) && session.snapshot().is_some_and(|snapshot| {
                snapshot.invocations.iter().all(|record| {
                    record
                        .cancellation_delivery
                        .as_ref()
                        .is_none_or(|receipt| receipt.acknowledged())
                })
            }) && session
                .snapshot()
                .and_then(|snapshot| snapshot.lease.as_ref())
                .is_some_and(|lease| lease.sdk_cleanup_acknowledged(&scope))
        }))
    }

    async fn close_cold(
        &self,
        service: &ConversationService,
        acquisition: Option<&super::super::OpeningResources>,
        actor: &ActionContext,
    ) -> ResourceReport {
        let mut report = service.cold_owned_resources(&self.id, acquisition).await;
        match self.join_cold_evidence(service, actor, acquisition).await {
            Ok(true) => {}
            Ok(false) => report.evidence = EvidenceFact::Pending,
            Err(error) => {
                tracing::warn!(conversation_id = %self.id, %error, "restored resource evidence remains unacknowledged");
                report.evidence = EvidenceFact::Failed;
            }
        }
        report
    }

    async fn join_cold_evidence(
        &self,
        service: &ConversationService,
        actor: &ActionContext,
        acquisition: Option<&super::super::OpeningResources>,
    ) -> Result<bool, ConversationError> {
        let mut history = self.history.lock().await;
        if history.is_none() {
            let committed = service
                .inner
                .storage
                .read_committed(conversation_session(&self.id))
                .await?;
            let has_decline = committed
                .as_ref()
                .and_then(|session| session.snapshot())
                .is_some_and(|snapshot| {
                    snapshot.invocations.iter().any(|record| {
                        record
                            .cancellation_delivery
                            .as_ref()
                            .is_some_and(|decision| !decision.acknowledged())
                            || record
                                .decline
                                .as_ref()
                                .is_some_and(|decision| !decision.acknowledged())
                    }) || !owed_turn_ids(snapshot).is_empty()
                });
            if !has_decline {
                let acknowledged = self.sdk_cleanup_acknowledged(service, acquisition).await?;
                if acknowledged {
                    service.clear_mark(&self.id).await?;
                }
                return Ok(acknowledged);
            }
            let record = super::super::load_conversation(service.inner.metadata.as_ref(), &self.id)
                .await?
                .ok_or(ConversationError::NotFound)?;
            let place = service.agent_brief(&self.id).await?;
            let configured = service
                .inner
                .agents
                .resolve_for(
                    record.agent().ok_or(ConversationError::AgentUnsupported)?,
                    record.model().as_str(),
                    record.approval_mode(),
                    &place,
                )
                .await?;
            let manager = crate::application::callers_run::open_session(
                conversation_session(&self.id),
                service.inner.storage.clone(),
                service.inner.creating.message_commit_clock.clone(),
            )
            .await?;
            let agent = Agent::open(AgentParts {
                provider: configured.provider,
                session: manager,
                audit: configured.execution_audit,
                actor: actor.clone().into(),
                models: None,
                hooks: Vec::new(),
                lifetime: None,
            });
            let agent = agent.await;
            *history = Some(agent.map_err(|error| ConversationError::Start(error.why().clone()))?);
        }
        let agent = history.as_ref().expect("restored decline owner");
        let recovery = agent.acting_as(actor.clone().into()).recovery();
        recovery.settle().await?;
        for owed in recovery.list().await {
            recovery.decline(owed.id()).await?;
        }
        recovery.settle().await?;
        agent.session().save_retained_lease_records().await?;
        // Startup may not have loaded the live retry index yet. Join the durable mark owner.
        // This writer has acknowledged its own history. The existing Resources
        // adapter, not a redundant storage lease, retains the other obligations.
        *history = None;
        service.turns_ended(&self.id);
        if !self.sdk_cleanup_acknowledged(service, acquisition).await? {
            return Ok(false);
        }
        service.clear_mark(&self.id).await?;
        Ok(true)
    }

    async fn close_acquired(
        &self,
        service: &ConversationService,
        initiator: &Initiator,
    ) -> ResourceReport {
        let failed = ResourceReport {
            physical: PhysicalFact::Failed,
            evidence: EvidenceFact::Pending,
        };
        let actor = match initiator {
            Initiator::Host(actor) => {
                ActionContext::new(actor.principal_id(), actor.surface_id(), actor.request_id())
            }
            Initiator::Runtime => {
                ActionContext::new("gateway", "owned_cleanup", self.id.to_string())
            }
        };
        let Ok(actor) = actor else {
            return failed;
        };
        let slot = service
            .inner
            .conversations
            .lock()
            .await
            .get(&self.id)
            .cloned();
        let Some(slot) = slot else {
            return self
                .close_cold(service, self.acquisition.as_deref(), &actor)
                .await;
        };
        // A pending or failed opening may retain a newer physical hold before
        // its lease is published. Historical cleanup cannot release that owner.
        let Some(live) = slot.value.get().and_then(|live| live.as_ref().ok()) else {
            if slot
                .value
                .get()
                .is_some_and(|result| result.as_ref().is_err_and(|failure| !failure.holds))
            {
                if !slot
                    .acquisition
                    .released(service.inner.deletion_budgets.stop)
                    .await
                {
                    return failed;
                }
                let report = self
                    .close_cold(service, Some(&slot.acquisition), &actor)
                    .await;
                if report.physical == PhysicalFact::Released
                    && report.evidence == EvidenceFact::Acknowledged
                {
                    let mut slots = service.inner.conversations.lock().await;
                    if slots
                        .get(&self.id)
                        .is_some_and(|current| Arc::ptr_eq(current, &slot))
                    {
                        slots.remove(&self.id);
                    }
                }
                return report;
            }
            return failed;
        };
        // Use the same stop owner as conversation Close: it declines historical
        // owed work and retires the unfinished mark only after acknowledgement.
        // Hold this exact Slot for the resource report's retirement below.
        let ended_by = initiator_of(&actor);
        let close = service
            .stopping(
                &self.id,
                slot.clone(),
                None,
                StopBy {
                    actor: &actor,
                    ended_by: &ended_by,
                    cause: LeaseEndCause::Closed,
                    end: AgentEnd::Close,
                },
                ConfirmedClose::HoldSlot,
            )
            .await;
        match (live.lease.cleanup(), close) {
            (Some(_), Ok(_)) => {
                service.release_slot(&self.id, &slot).await;
                ResourceReport {
                    physical: PhysicalFact::Released,
                    evidence: EvidenceFact::Acknowledged,
                }
            }
            (Some(_), Err(_)) => ResourceReport {
                physical: PhysicalFact::Released,
                evidence: EvidenceFact::Failed,
            },
            (None, _) => failed,
        }
    }
}

impl ConversationService {
    /// Source-directed admission and submission share Stop's capture boundary.
    /// The supervisor retains admission through command/queue acknowledgement
    /// even when the tool's response waiter disappears.
    pub async fn submit_agent_command(
        &self,
        storage: Arc<dyn CreationStorage>,
        target: ConversationId,
        source: AgentToolSource,
        execution: String,
        message: SubmittedMessage,
        mode: SubmissionMode,
    ) -> Result<SubmittedCommand, MutationFailure<ConversationError>> {
        let service = self.clone();
        nessa_telemetry::spawn(async move {
            let _admission = service
                .agent_thread_admission(&[source.conversation(), &target])
                .await
                .map_err(MutationFailure::Target)?;
            let caller = source.caller();
            let author = source.author().map_err(MutationFailure::Target)?;
            let live = service
                .resolve(source.conversation(), &caller)
                .await
                .map_err(MutationFailure::Target)?;
            if live.agent.state().running().map(ExecutionId::as_str) != Some(source.execution())
                || service
                    .captured_stop_actor(source.conversation(), source.execution(), &caller)
                    .await
                    .map_err(MutationFailure::Target)?
                    .is_some()
            {
                return Err(MutationFailure::Target(ConversationError::Unavailable));
            }
            if !source.owner_initiated() {
                service
                    .check_project_message(&source, &target)
                    .await
                    .map_err(MutationFailure::Target)?;
            }
            let started = target.clone();
            let submitted = service
                .submit_command_origin(
                    storage,
                    target,
                    caller.clone(),
                    caller,
                    Initiation::agent(author),
                    false,
                    execution,
                    message,
                    mode,
                    true,
                    None,
                )
                .await;
            if submitted.is_ok() {
                if let Some(ownership) = service.inner.ownership.get() {
                    ownership.unstarted().remove(&started);
                }
            }
            submitted
        })
        .await
        .map_err(|error| MutationFailure::TaskFault(CreationTaskFault::from_join_error(error)))?
    }
}

fn creation_policy(mode: Option<ConversationApprovalMode>) -> ApprovalPolicy {
    ApprovalPolicy::new(
        mode.unwrap_or(ConversationApprovalMode::Ask).as_str(),
        "ordinary-creation",
        "gateway-creation",
    )
    .expect("static ordinary creation policy")
}

pub const CREATE_STEP: &str = "create";

impl ConversationService {
    pub fn creation_spawned(&self, principal: &str, surface: &str, action: &str) -> bool {
        self.inner.ownership.get().is_some_and(|ownership| {
            ownership
                .coordinator
                .spawn_progress(&creation_request(principal, surface, action))
                .is_some()
        })
    }

    pub async fn conversation_exists(
        &self,
        id: &ConversationId,
    ) -> Result<bool, ConversationError> {
        Ok(
            super::super::load_conversation(self.inner.metadata.as_ref(), id)
                .await?
                .is_some(),
        )
    }
}

pub(in crate::application::service) fn creation_request(
    principal: &str,
    surface: &str,
    action: &str,
) -> SpawnRequestId {
    let bytes = serde_json::to_vec(&(principal, surface, action)).expect("strings serialize");
    SpawnRequestId::new(format!("create-{:x}", Sha256::digest(bytes))).expect("digest identity")
}

impl ConversationService {
    pub(in crate::application::service) async fn has_threads_at_work(
        &self,
        id: &ConversationId,
    ) -> bool {
        let Some(ownership) = self.inner.ownership.get() else {
            return false;
        };
        let session = conversation_session(id);
        match ownership.coordinator.active_lifetime_for_session(&session) {
            Some(lifetime) => self.threads_at_work(ownership, &lifetime, 1).await > 0,
            None => false,
        }
    }

    /// How many of `parent`'s open threads are at work now, counting no
    /// further than `limit`: a thread whose agent is open and is running or
    /// owes a turn, or has had none yet. A thread parked, closed, or done
    /// with its work is not at work.
    async fn threads_at_work(
        &self,
        ownership: &Ownership,
        parent: &AgentLifetimeId,
        limit: usize,
    ) -> usize {
        let mut at_work = 0;
        let mut cursor = None;
        loop {
            let Ok(page) = ownership
                .coordinator
                .children(parent, cursor.as_ref(), MAX_READ_PAGE)
            else {
                // An unreadable family is counted full: refusing one
                // creation is safer than going past the bound.
                return limit;
            };
            for child in &page.children {
                if child.state != LifetimeState::Open {
                    continue;
                }
                let Ok(id) = ConversationId::new(child.session.as_str()) else {
                    continue;
                };
                // Made and not yet given its first task counts too: an agent
                // that makes threads first and sends to them after is
                // bounded the same.
                // One whose agent is open with a turn saved has started,
                // however its first message came.
                let working = match self.live(&id).await {
                    Some(live) => {
                        let started = live
                            .agent
                            .session()
                            .snapshot()
                            .await
                            .is_some_and(|snapshot| !snapshot.invocations.is_empty());
                        if started {
                            ownership.unstarted().remove(&id);
                        }
                        !live.agent.state().unfinished().is_empty()
                    }
                    None => false,
                };
                if working || ownership.unstarted().contains(&id) {
                    at_work += 1;
                    if at_work >= limit {
                        return at_work;
                    }
                }
            }
            match page.next {
                Some(next) => cursor = Some(next),
                None => return at_work,
            }
        }
    }
}
