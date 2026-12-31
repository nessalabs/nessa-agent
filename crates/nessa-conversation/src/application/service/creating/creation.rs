use super::super::{
    conversation_session, load_conversation, ConversationCaller, ConversationError, ConversationId,
    ConversationService, RequestedAgent, RequestedConversation,
};
use crate::application::{AskedVersion, Base};
use nessa_agent_domain::agent_execution::subagents::{SpawnBinding, TaskDigest};
use nessa_agent_engine::agent_execution::commands::CreationCoordinator;
use nessa_agent_engine::handles::{Phase, StartFault};
use nessa_agent_ports::agent_execution::commands::{
    CreationBinding, CreationFailure, CreationFuture, CreationInitializationFailure,
    CreationReceipt, CreationStage, CreationStorage, CreationStorageError, CreationStorageLease,
    CreationTarget, CreationTaskFault,
};
use nessa_telemetry::Run;
use nessa_types::agents::AgentId;
use sha2::{Digest, Sha256};
use std::sync::{Arc, Mutex};

impl ConversationService {
    pub async fn create_command(
        &self,
        storage: Arc<dyn CreationStorage>,
        id: ConversationId,
        caller: ConversationCaller,
        requested: RequestedConversation,
    ) -> Result<CreationReceipt, CreationFailure<ConversationError>> {
        self.create_with_intent(storage, id, caller, requested, None)
            .await
    }

    pub(in crate::application::service) async fn create_child_command(
        &self,
        storage: Arc<dyn CreationStorage>,
        id: ConversationId,
        caller: ConversationCaller,
        requested: RequestedConversation,
        preparation: TaskDigest,
    ) -> Result<CreationReceipt, CreationFailure<ConversationError>> {
        self.create_with_intent(storage, id, caller, requested, Some(preparation))
            .await
    }

    async fn create_with_intent(
        &self,
        storage: Arc<dyn CreationStorage>,
        id: ConversationId,
        caller: ConversationCaller,
        requested: RequestedConversation,
        child: Option<TaskDigest>,
    ) -> Result<CreationReceipt, CreationFailure<ConversationError>> {
        let new_only = child.is_some();
        let binding = match child {
            Some(digest) => child_binding(&id, &caller, &digest),
            None => binding(&id, &caller, &requested),
        }
        .map_err(CreationFailure::Target)?;
        let creation = match self.inner.records.creations().try_lock(&id) {
            Some(creation) => creation,
            None => {
                let actor = binding.actor();
                drop(
                    storage
                        .open_creation(
                            actor.principal_id().into(),
                            actor.request_id().into(),
                            false,
                        )
                        .await
                        .map_err(CreationFailure::Storage)?,
                );
                self.inner.records.creations().lock(&id).await
            }
        };
        if !new_only {
            if let Some(reopened) = self
                .reopen_owned(storage.clone(), &id, &caller, &requested, &binding)
                .await?
            {
                return Ok(reopened);
            }
        }
        let service = self.clone();
        nessa_telemetry::spawn(async move {
            let _creation = creation;
            let _admission = service
                .admit()
                .await
                .map_err(ConversationError::from)
                .map_err(CreationFailure::Target)?;
            let target = Arc::new(Target {
                run: Run::here(),
                service: service.clone(),
                id,
                caller,
                requested: Mutex::new(Some(requested)),
                new_only,
            });
            CreationCoordinator::new(storage)
                .create(binding, target)
                .await
        })
        .await
        .map_err(|error| CreationFailure::TaskFault(CreationTaskFault::from_join_error(error)))?
    }

    pub async fn lookup_creation(
        &self,
        storage: Arc<dyn CreationStorage>,
        id: ConversationId,
        caller: ConversationCaller,
        requested: RequestedConversation,
    ) -> Result<Option<CreationReceipt>, CreationFailure<ConversationError>> {
        let binding = binding(&id, &caller, &requested).map_err(CreationFailure::Target)?;
        let target = Target {
            run: Run::here(),
            service: self.clone(),
            id,
            caller,
            requested: Mutex::new(None),
            new_only: false,
        };
        CreationCoordinator::new(storage)
            .lookup(&binding, &target)
            .await
    }

    pub(in crate::application::service) async fn lookup_child_creation(
        &self,
        storage: Arc<dyn CreationStorage>,
        id: ConversationId,
        caller: ConversationCaller,
        preparation: TaskDigest,
    ) -> Result<Option<CreationReceipt>, CreationFailure<ConversationError>> {
        let binding = child_binding(&id, &caller, &preparation).map_err(CreationFailure::Target)?;
        let target = Target {
            run: Run::here(),
            service: self.clone(),
            id,
            caller,
            requested: Mutex::new(None),
            new_only: true,
        };
        CreationCoordinator::new(storage)
            .lookup(&binding, &target)
            .await
    }

    pub(in crate::application::service) async fn has_child_creation_receipt(
        &self,
        storage: Arc<dyn CreationStorage>,
        id: &ConversationId,
        caller: &ConversationCaller,
        preparation: &TaskDigest,
    ) -> Result<bool, ConversationError> {
        let binding = child_binding(id, caller, preparation)?;
        let lease = match storage
            .open_creation(
                caller.principal_id.as_str().into(),
                caller.action_id.clone(),
                false,
            )
            .await
        {
            Ok(Some(lease)) => lease,
            Ok(None) | Err(CreationStorageError::ForeignRequest) => return Ok(false),
            Err(CreationStorageError::Storage(error)) => return Err(error.into()),
            Err(
                CreationStorageError::TaskFault(_) | CreationStorageError::UnsupportedObservation,
            ) => return Err(ConversationError::Unavailable),
        };
        match lease.load(binding.actor().request_id()).await {
            Ok(Some(receipt)) if receipt.binding() == &binding => match receipt.stage() {
                CreationStage::Ready => Ok(true),
                CreationStage::Attempted => Err(ConversationError::Unavailable),
                CreationStage::Accepted => Ok(false),
            },
            Ok(_) | Err(CreationStorageError::ForeignRequest) => Ok(false),
            Err(CreationStorageError::Storage(error)) => Err(error.into()),
            Err(
                CreationStorageError::TaskFault(_) | CreationStorageError::UnsupportedObservation,
            ) => Err(ConversationError::Unavailable),
        }
    }

    pub(in crate::application::service) async fn unstarted_child_creation(
        &self,
        id: &ConversationId,
        binding: &SpawnBinding,
    ) -> Result<Option<Arc<dyn CreationStorageLease>>, ConversationError> {
        let parent = ConversationId::new(binding.parent_session.as_str())
            .map_err(|_| ConversationError::InvalidInput)?;
        let Some(parent) = load_conversation(self.inner.metadata.as_ref(), &parent).await? else {
            return Ok(None);
        };
        let person = parent.creation().creator();
        let storage = self.commands().ok_or(ConversationError::Unavailable)?;
        let failure = |error| match error {
            CreationStorageError::Storage(error) => ConversationError::from(error),
            CreationStorageError::TaskFault(_)
            | CreationStorageError::ForeignRequest
            | CreationStorageError::UnsupportedObservation => ConversationError::Unavailable,
        };
        for observed in storage
            .creations(person.as_str().into())
            .await
            .map_err(failure)?
        {
            let actor = observed.binding().actor();
            if observed.stage() != CreationStage::Accepted
                || super::owned_threads::creation_request(
                    actor.principal_id(),
                    actor.surface_id(),
                    actor.request_id(),
                ) != binding.request_id
            {
                continue;
            }
            let caller =
                ConversationCaller::owner_of(&parent, actor.surface_id(), actor.request_id())?;
            if observed.binding() != &child_binding(id, &caller, &binding.task_digest)? {
                continue;
            }
            let Some(lease) = storage
                .open_creation(
                    actor.principal_id().into(),
                    actor.request_id().into(),
                    false,
                )
                .await
                .map_err(failure)?
            else {
                continue;
            };
            if lease
                .load(actor.request_id())
                .await
                .map_err(failure)?
                .as_ref()
                == Some(&observed)
            {
                return Ok(Some(lease));
            }
        }
        Ok(None)
    }

    async fn reopen_owned(
        &self,
        storage: Arc<dyn CreationStorage>,
        id: &ConversationId,
        caller: &ConversationCaller,
        requested: &RequestedConversation,
        binding: &CreationBinding,
    ) -> Result<Option<CreationReceipt>, CreationFailure<ConversationError>> {
        let saved = match storage
            .open_creation(
                binding.actor().principal_id().into(),
                binding.actor().request_id().into(),
                false,
            )
            .await
        {
            Ok(Some(lease)) => match lease.load(binding.actor().request_id()).await {
                Ok(saved) => saved,
                Err(CreationStorageError::ForeignRequest) => return Err(CreationFailure::Conflict),
                Err(error) => return Err(CreationFailure::Storage(error)),
            },
            Ok(None) => None,
            Err(error) => return Err(CreationFailure::Storage(error)),
        };
        if saved.is_some() {
            return Ok(None);
        }
        let Some(record) = load_conversation(self.inner.metadata.as_ref(), id)
            .await
            .map_err(CreationFailure::Target)?
        else {
            return Ok(None);
        };
        self.access()
            .admit(&record, caller)
            .map_err(ConversationError::from)
            .map_err(CreationFailure::Target)?;
        if requested.fork && !super::super::moving::handoffs::created_by(&record, caller) {
            return Err(CreationFailure::Conflict);
        }
        self.create(
            id.clone(),
            caller.clone(),
            RequestedConversation {
                agent: requested.agent,
                model: requested.model.clone(),
                approval_mode: requested.approval_mode,
                environment: None,
                channel: None,
                begun_by: None,
                fork: false,
                side_of: None,
                effort: requested.effort.clone(),
                base: None,
                is_placed: false,
                about: None,
                starts_with: None,
            },
        )
        .await
        .map_err(CreationFailure::Target)?;
        let accepted = CreationReceipt::accepted(binding.clone());
        let attempted = accepted
            .advance(CreationStage::Attempted)
            .map_err(|error| CreationFailure::Storage(CreationStorageError::Storage(error)))?;
        Ok(Some(attempted.advance(CreationStage::Ready).map_err(
            |error| CreationFailure::Storage(CreationStorageError::Storage(error)),
        )?))
    }
}
struct Target {
    run: Run,
    service: ConversationService,
    id: ConversationId,
    caller: ConversationCaller,
    requested: Mutex<Option<RequestedConversation>>,
    new_only: bool,
}
impl CreationTarget for Target {
    type Error = ConversationError;
    fn check(
        &self,
        _: &CreationBinding,
        stage: Option<CreationStage>,
    ) -> CreationFuture<'_, (), Self::Error> {
        Box::pin(async move {
            let checked = async {
                if let Some(record) =
                    load_conversation(self.service.inner.metadata.as_ref(), &self.id).await?
                {
                    self.service.access().admit(&record, &self.caller)?;
                    if self.new_only && matches!(stage, None | Some(CreationStage::Accepted)) {
                        return Err(ConversationError::RequestConflict);
                    }
                    if stage.is_some()
                        && (record.creation().action() != self.caller.action_id
                            || record.creation().surface() != self.caller.surface_id)
                    {
                        return Err(ConversationError::RequestConflict);
                    }
                } else if stage == Some(CreationStage::Ready) {
                    return Err(ConversationError::NotFound);
                }
                Ok(())
            }
            .await;
            checked.map_err(|cause| {
                if self.new_only && matches!(stage, None | Some(CreationStage::Accepted)) {
                    ConversationError::ChildCreationRefused(Box::new(cause))
                } else {
                    cause
                }
            })
        })
    }
    fn initialize(
        &self,
        _: &CreationBinding,
    ) -> CreationFuture<'_, (), CreationInitializationFailure<Self::Error>> {
        let requested = self
            .requested
            .lock()
            .map_err(|_| ConversationError::Unavailable)
            .and_then(|mut requested| requested.take().ok_or(ConversationError::RequestConflict));
        Box::pin(self.run.carry(async move {
            let live = self
                .service
                .create_admitted(
                    self.id.clone(),
                    self.caller.clone(),
                    requested.map_err(CreationInitializationFailure::Target)?,
                    self.new_only,
                )
                .await
                .map_err(CreationInitializationFailure::Target)?;
            live.join_attachment_owner()
                .await
                .map_err(CreationInitializationFailure::TaskFault)?;
            let state = live.agent.state();
            let unrecorded = state.unrecorded().map(StartFault::Unrecorded);
            let not_there = (state.phase() != Phase::Ready).then_some(StartFault::Interrupted);
            match state.start_fault().cloned().or(unrecorded).or(not_there) {
                None => Ok(()),
                Some(fault) => Err(CreationInitializationFailure::Target(
                    ConversationError::Start(fault),
                )),
            }
        }))
    }
}
fn binding(
    id: &ConversationId,
    caller: &ConversationCaller,
    requested: &RequestedConversation,
) -> Result<CreationBinding, ConversationError> {
    let agent = match requested.agent {
        None => None,
        Some(RequestedAgent::Known(agent)) => Some(agent),
        Some(RequestedAgent::Unknown) => return Err(ConversationError::InvalidInput),
    };
    let agent = agent.as_ref().map(AgentId::name);
    let channel = requested
        .channel
        .as_ref()
        .filter(|channel| !channel.is_default())
        .map(|channel| channel.as_str());
    let environment = if requested.fork {
        None
    } else {
        requested.environment.clone()
    };
    let canonical = match (environment.as_deref(), channel) {
        (None, None) => serde_json::to_vec(&(
            caller.organization_id.as_str(),
            agent,
            requested.model.as_deref(),
            requested.approval_mode.map(|mode| mode.as_str()),
        )),
        (Some(environment), None) => serde_json::to_vec(&(
            caller.organization_id.as_str(),
            agent,
            requested.model.as_deref(),
            requested.approval_mode.map(|mode| mode.as_str()),
            environment,
        )),
        (environment, Some(channel)) => serde_json::to_vec(&(
            caller.organization_id.as_str(),
            agent,
            requested.model.as_deref(),
            requested.approval_mode.map(|mode| mode.as_str()),
            environment,
            channel,
        )),
    }
    .map_err(|_| ConversationError::InvalidInput)?;
    let mut digest = Sha256::new();
    digest.update(b"nessa.sessions.create\0");
    digest.update(canonical);
    if let Some(level) = &requested.effort {
        digest.update(b"\0effort\0");
        digest.update(level.as_str());
    }
    if let Some(base) = &requested.base {
        let (place, branch) = match base {
            Base::Branch { branch, own_copy } if *own_copy => ("\0own-copy-of\0", branch.as_str()),
            Base::Branch { branch, .. } => ("\0on-branch\0", branch.as_str()),
            Base::ByItself => ("\0by-itself\0", ""),
        };
        digest.update(place);
        digest.update(branch);
    }
    if let Some(start) = &requested.starts_with {
        let saved = |asked: &AskedVersion| (asked.name.clone(), asked.version);
        let agent = start.agent.as_ref().map(saved);
        let skills: Vec<_> = start.skills.iter().map(saved).collect();
        let canonical = serde_json::to_vec(&(agent, skills));
        digest.update(b"\0starts-with\0");
        digest.update(canonical.map_err(|_| ConversationError::InvalidInput)?);
    }
    if let Some(source) = &requested.side_of {
        digest.update(b"\0beside\0");
        digest.update(source.to_string());
    }
    Ok(CreationBinding::new(
        caller.actor()?,
        conversation_session(id),
        digest.finalize().into(),
    ))
}

fn child_binding(
    id: &ConversationId,
    caller: &ConversationCaller,
    preparation: &TaskDigest,
) -> Result<CreationBinding, ConversationError> {
    let mut digest = Sha256::new();
    digest.update(b"nessa.conversation.prepare-child\0");
    digest.update(preparation.as_str());
    Ok(CreationBinding::new(
        caller.actor()?,
        conversation_session(id),
        digest.finalize().into(),
    ))
}

#[cfg(test)]
#[path = "../../../../tests/conversation/creation_commands.rs"]
mod tests;
