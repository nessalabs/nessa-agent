use std::sync::{Arc, RwLock};

use async_trait::async_trait;
use nessa_auth::{
    application::{
        ports::{
            AccessError, AccessReader, Clock, PolicyEvaluator, PortFuture, SessionEvidence,
            SessionVerifier, VerifiedSessionCredential,
        },
        session::ResumeSession,
    },
    domain::{AudienceId, CredentialId, Resource},
};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::commands::MutationFailure;

use crate::conversation::application::{ConversationError, ConversationService};
use crate::external_events::{
    application::{AdmissionFailure, EventBinding},
    domain::EventId,
};
use crate::nessa_cloud::webhooks::application::{HooksTurnAdmitter, TurnAdmissionError};
use crate::nessa_cloud::webhooks::domain::{HookCreator, HookId};

struct VaultAuthenticatedHookVerifier {
    expected_audience: AudienceId,
}

impl SessionVerifier for VaultAuthenticatedHookVerifier {
    fn verify_session<'a>(
        &'a self,
        evidence: &'a SessionEvidence,
        audience: &'a AudienceId,
    ) -> PortFuture<'a, VerifiedSessionCredential> {
        let expected = self.expected_audience.clone();
        Box::pin(async move {
            if audience != &expected {
                return Err(AccessError::IdentityMismatch);
            }
            let raw = std::str::from_utf8(evidence.expose_bytes())
                .map_err(|_| AccessError::InvalidCredential)?;
            let credential_id =
                CredentialId::new(raw).map_err(|_| AccessError::InvalidCredential)?;
            Ok(VerifiedSessionCredential { credential_id })
        })
    }
}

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

#[async_trait]
impl HooksTurnAdmitter for EventBindingTurnAdmitter {
    async fn admit_turn(
        &self,
        hook_id: &HookId,
        creator: &HookCreator,
        conversation_id: &str,
        event_id: &str,
        text: String,
    ) -> Result<String, TurnAdmissionError> {
        let Some(service) = self.current_conversations() else {
            return Err(TurnAdmissionError::TransientUnavailable);
        };
        let Some(commands) = service.commands() else {
            return Err(TurnAdmissionError::TransientUnavailable);
        };
        let conversation = ConversationId::new(conversation_id)
            .map_err(|_| TurnAdmissionError::ConversationUnavailable)?;

        let evidence = SessionEvidence::new(creator.credential_id.as_bytes().to_vec())
            .map_err(|_| TurnAdmissionError::UnauthorizedCreator)?;
        let verifier = VaultAuthenticatedHookVerifier {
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
        .map_err(map_access_error)?;

        let context = session.context();
        if context.organization_id().as_str() != creator.organization_id
            || context.principal_id().as_str() != creator.principal_id
        {
            return Err(TurnAdmissionError::UnauthorizedCreator);
        }

        let binding_id = EventId::new(format!("cloud-hook:{}:{conversation_id}", hook_id.as_str()))
            .map_err(|_| TurnAdmissionError::ConversationUnavailable)?;
        let delivery_id = EventId::new(event_id.to_owned())
            .map_err(|_| TurnAdmissionError::ConversationUnavailable)?;

        let binding = EventBinding {
            id: binding_id,
            conversation,
            session,
            resource: self.gateway_resource.clone(),
            access: self.access.clone(),
            policy: self.policy.clone(),
            clock: self.clock.clone(),
            service: (*service).clone(),
            commands,
        };

        match binding.admit(&delivery_id, text).await {
            Ok(admitted) => Ok(admitted.execution_id),
            Err(AdmissionFailure::Access(err)) => Err(map_access_error(err)),
            Err(AdmissionFailure::Submit(MutationFailure::Target(target_err))) => {
                Err(map_conversation_error(target_err))
            }
            Err(
                AdmissionFailure::Submit(MutationFailure::Storage(_))
                | AdmissionFailure::Submit(MutationFailure::TaskFault(_))
                | AdmissionFailure::Submit(MutationFailure::Conflict)
                | AdmissionFailure::Submit(MutationFailure::Interrupted(_))
                | AdmissionFailure::NotDispatched,
            ) => Err(TurnAdmissionError::TransientUnavailable),
        }
    }
}

fn map_access_error(error: AccessError) -> TurnAdmissionError {
    match error {
        AccessError::Unavailable => TurnAdmissionError::TransientUnavailable,
        _ => TurnAdmissionError::UnauthorizedCreator,
    }
}

fn map_conversation_error(error: ConversationError) -> TurnAdmissionError {
    match error {
        ConversationError::Unavailable
        | ConversationError::Metadata
        | ConversationError::Audit
        | ConversationError::Storage(_)
        | ConversationError::AdmissionEvidence { .. }
        | ConversationError::Capacity
        | ConversationError::ThreadLimit => TurnAdmissionError::TransientUnavailable,
        ConversationError::Revoked
        | ConversationError::RevokedAfterSave
        | ConversationError::PrincipalFenced => TurnAdmissionError::UnauthorizedCreator,
        _ => TurnAdmissionError::ConversationUnavailable,
    }
}
