use std::sync::{Arc, RwLock};

use async_trait::async_trait;
use nessa_agent_ports::agent_execution::{
    commands::{CreationStorageError, MutationFailure},
    sessions::StorageError,
};
use nessa_auth_ports::{
    application::ports::AccessError, application::ports::AccessReader, application::ports::Clock,
    application::ports::PolicyEvaluator, application::ports::SessionEvidence,
    application::session::AuthenticatedSession, application::session::ResumeSession,
    domain::AudienceId, domain::Resource,
};
use nessa_session_view::domain::ConversationId;

use crate::external_events::{
    application::{AdmissionFailure, EventBinding},
    domain::EventId,
};
use crate::nessa_cloud::infrastructure::KnownCredential;
use crate::nessa_cloud::webhooks::application::{
    CannotTake, HooksTurnAdmitter, NoTurn, TurnRequest,
};
use crate::nessa_cloud::webhooks::domain::HookCreator;
use nessa_conversation::application::{
    ConversationCaller, ConversationError, ConversationService, EVENT_SURFACE_PREFIX,
};

pub struct EventBindingTurnAdmitter {
    audience: AudienceId,
    gateway_resource: Resource,
    access: Arc<dyn AccessReader>,
    policy: Arc<dyn PolicyEvaluator>,
    clock: Arc<dyn Clock>,
    conversations: RwLock<Option<Arc<ConversationService>>>,
}

impl EventBindingTurnAdmitter {
    pub fn new(
        audience: AudienceId,
        gateway_resource: Resource,
        access: Arc<dyn AccessReader>,
        policy: Arc<dyn PolicyEvaluator>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            audience,
            gateway_resource,
            access,
            policy,
            clock,
            conversations: RwLock::new(None),
        }
    }

    pub fn set_conversations(&self, service: Arc<ConversationService>) {
        let mut guard = self
            .conversations
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *guard = Some(service);
    }

    fn current_conversations(&self) -> Option<Arc<ConversationService>> {
        self.conversations
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

impl EventBindingTurnAdmitter {
    async fn session_of(&self, creator: &HookCreator) -> Result<AuthenticatedSession, NoTurn> {
        let evidence = SessionEvidence::new(creator.credential_id.as_bytes().to_vec())
            .map_err(|_| NoTurn::UnauthorizedCreator)?;
        let verifier = KnownCredential {
            expected_audience: self.audience.clone(),
        };
        let (session, _) = ResumeSession {
            policy: self.policy.as_ref(),
            verifier: &verifier,
            access: self.access.as_ref(),
            clock: self.clock.as_ref(),
        }
        .execute(&evidence, &self.audience)
        .await
        .map_err(from_access)?;
        let context = session.context();
        if context.organization_id().as_str() != creator.organization_id
            || context.principal_id().as_str() != creator.principal_id
        {
            return Err(NoTurn::UnauthorizedCreator);
        }
        Ok(session)
    }
}

#[async_trait]
impl HooksTurnAdmitter for EventBindingTurnAdmitter {
    async fn can_take(
        &self,
        creator: &HookCreator,
        conversation_id: &str,
    ) -> Result<(), CannotTake> {
        let service = self.current_conversations();
        let service = service.ok_or(CannotTake::CannotTell)?;
        let conversation = ConversationId::new(conversation_id)
            .map_err(|_| CannotTake::ConversationUnavailable)?;
        let session = self.session_of(creator).await;
        let session = session.map_err(|problem| match problem {
            NoTurn::UnauthorizedCreator => CannotTake::UnauthorizedCreator,
            _ => CannotTake::CannotTell,
        })?;
        let context = session.context();
        let caller = ConversationCaller {
            organization_id: context.organization_id().clone(),
            principal_id: context.principal_id().clone(),
            surface_id: format!("{EVENT_SURFACE_PREFIX}cloud-hook"),
            action_id: format!("cloud-hook-check-{conversation_id}"),
            person: None,
        };
        let may = service.may_submit(&conversation, &caller).await;
        may.map_err(|error| match error {
            ConversationError::NotFound | ConversationError::Deleted => {
                CannotTake::ConversationUnavailable
            }
            _ => CannotTake::CannotTell,
        })
    }

    async fn admit_turn(&self, turn: TurnRequest<'_>) -> Result<String, NoTurn> {
        let service = self.current_conversations().ok_or(NoTurn::Later)?;
        let commands = service.commands().ok_or(NoTurn::Later)?;
        let conversation_id = turn.conversation_id;
        let conversation = ConversationId::new(conversation_id).map_err(|_| NoTurn::Refused)?;
        let session = self.session_of(turn.creator).await?;
        let binding_id = format!("cloud-hook:{}:{conversation_id}", turn.hook_id.as_str());
        let binding = EventBinding {
            id: EventId::new(binding_id).map_err(|_| NoTurn::Refused)?,
            conversation,
            session,
            resource: self.gateway_resource.clone(),
            access: self.access.clone(),
            policy: self.policy.clone(),
            clock: self.clock.clone(),
            service: (*service).clone(),
            commands,
        };
        let event = EventId::new(turn.event_id.to_owned()).map_err(|_| NoTurn::Refused)?;
        let admitted = binding.admit(&event, turn.text.to_owned()).await;
        admitted
            .map(|admitted| admitted.execution_id)
            .map_err(from_admission)
    }
}

fn from_admission(failure: AdmissionFailure) -> NoTurn {
    match failure {
        AdmissionFailure::Access(error) => from_access(error),
        AdmissionFailure::NotDispatched => NoTurn::Refused,
        AdmissionFailure::Submit(MutationFailure::Conflict) => NoTurn::EventIdReused,
        AdmissionFailure::Submit(MutationFailure::Interrupted(_)) => NoTurn::Unconfirmed,
        AdmissionFailure::Submit(MutationFailure::Target(error)) => from_conversation(error),
        AdmissionFailure::Submit(MutationFailure::Storage(
            CreationStorageError::ForeignRequest
            | CreationStorageError::Storage(
                StorageError::Corrupt(_) | StorageError::AnotherVersion { .. },
            ),
        )) => NoTurn::Unconfirmed,
        AdmissionFailure::Submit(MutationFailure::Storage(_) | MutationFailure::TaskFault(_)) => {
            NoTurn::Later
        }
    }
}

fn from_access(error: AccessError) -> NoTurn {
    if error.is_momentary() {
        NoTurn::Later
    } else {
        NoTurn::UnauthorizedCreator
    }
}

fn from_conversation(error: ConversationError) -> NoTurn {
    match error {
        ConversationError::Storage(
            StorageError::Corrupt(_) | StorageError::AnotherVersion { .. },
        ) => NoTurn::Unconfirmed,
        ConversationError::Unavailable
        | ConversationError::Metadata
        | ConversationError::Audit
        | ConversationError::Storage(_)
        | ConversationError::AdmissionEvidence { .. }
        | ConversationError::Capacity
        | ConversationError::ThreadLimit => NoTurn::Later,
        ConversationError::Revoked
        | ConversationError::RevokedAfterSave
        | ConversationError::PrincipalFenced => NoTurn::UnauthorizedCreator,
        _ => NoTurn::Unconfirmed,
    }
}
