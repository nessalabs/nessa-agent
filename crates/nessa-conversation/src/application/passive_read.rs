use super::metadata_target::load_conversation;
use super::{
    AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource, AccessSubject,
    AdmitOwnerPhoneReader, ConversationAccessPolicyEvaluator, ConversationRepository,
    OwnerPhonePolicyEvaluator, OwnerPhoneReceiverAuthority, Reader, RequestShape, ShareGrants,
};
use crate::domain::ReceiverBinding;
use nessa_auth_pairing::application::pairing::OwnerPhonePurposeSource;
use nessa_auth_ports::{
    application::{
        authorization::AuthorizeAction,
        ports::{AccessError, AccessRefusal, Decision},
        session::AuthenticatedSession,
    },
    domain::{Action, CredentialId, OwnerRef, Resource},
};
use nessa_conversation_core::ConversationId;
use nessa_session_view::read_scope::{CatalogueReadScope, ReadRefusal, ReceiverReadScope};
use std::{future::Future, pin::Pin, sync::Arc};

#[derive(Clone)]
pub struct AdmittedCatalogueRead {
    pub scope: CatalogueReadScope,
    pub reader: Reader,
}
impl AdmittedCatalogueRead {
    pub fn validate_reader(&self) -> Result<(), ReadRefusal> {
        let valid = match &self.reader {
            Reader::OwnerPhone(phone) => {
                let receiver = phone.receiver();
                receiver.receiver_id == self.scope.receiver_id
                    && self.scope.owner.organization() == &receiver.organization_id
                    && match self.scope.owner.subject() {
                        OwnerRef::Person(owner) => owner == &receiver.owner_id,
                        OwnerRef::Group(_) => false,
                    }
                    && receiver.access_epoch == self.scope.access_epoch
            }
            Reader::PairedDevice { receiver_id } => receiver_id == &self.scope.receiver_id,
            Reader::Owner => false,
        };
        if valid {
            Ok(())
        } else {
            Err(ReadRefusal::Unverifiable)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassiveRead {
    RecordHead,
    RecordPage,
    CatalogueHead,
    CatalogueManifest,
    CatalogueResolve,
}

pub trait PassiveReadGrants: Send + Sync {
    fn grant(&self, read: PassiveRead) -> Option<&'static str>;
}

pub trait ReceiverAuthority: Send + Sync {
    fn resolve<'a>(
        &'a self,
        credential_id: &'a CredentialId,
    ) -> Pin<Box<dyn Future<Output = Result<Option<ReceiverBinding>, ReadRefusal>> + Send + 'a>>;

    fn paired_device<'a>(
        &'a self,
        credential_id: &'a CredentialId,
    ) -> Pin<Box<dyn Future<Output = Result<Option<ReceiverBinding>, ReadRefusal>> + Send + 'a>>
    {
        self.resolve(credential_id)
    }
}

pub struct AdmitPassiveRead<'a> {
    pub authorization: AuthorizeAction<'a>,
    pub gateway: &'a Resource,
    pub receivers: &'a dyn ReceiverAuthority,
    pub conversations: &'a dyn ConversationRepository,
    pub grants: &'a dyn PassiveReadGrants,
    pub share_grants: &'a dyn ShareGrants,
    pub access_policy: Arc<dyn ConversationAccessPolicyEvaluator>,
    pub owner_phone_purposes: &'a dyn OwnerPhonePurposeSource,
    pub owner_phone_receivers: Option<&'a dyn OwnerPhoneReceiverAuthority>,
    pub owner_phone_policy: Arc<dyn OwnerPhonePolicyEvaluator>,
}

impl AdmitPassiveRead<'_> {
    pub async fn catalogue(
        &self,
        session: &AuthenticatedSession,
        receiver_id: &str,
        access_epoch: u64,
        read: PassiveRead,
    ) -> Result<CatalogueReadScope, ReadRefusal> {
        self.catalogue_admission(session, receiver_id, access_epoch, read)
            .await
            .map(|admitted| admitted.scope)
    }

    pub async fn catalogue_admission(
        &self,
        session: &AuthenticatedSession,
        receiver_id: &str,
        access_epoch: u64,
        read: PassiveRead,
    ) -> Result<AdmittedCatalogueRead, ReadRefusal> {
        let (binding, reader) = self
            .binding(session, receiver_id, access_epoch, read)
            .await?;
        if let Reader::OwnerPhone(phone) = &reader {
            phone.admit_catalogue(&binding.owner(), AccessAction::List)?;
        }
        Ok(AdmittedCatalogueRead {
            scope: CatalogueReadScope {
                owner: binding.owner(),
                receiver_id: binding.receiver_id,
                access_epoch: binding.access_epoch,
            },
            reader,
        })
    }

    pub async fn read_with<T, E, F, Fut>(
        &self,
        session: &AuthenticatedSession,
        conversation_id: &ConversationId,
        receiver_id: &str,
        access_epoch: u64,
        read: PassiveRead,
        source: F,
    ) -> Result<T, ReadRefusal>
    where
        F: FnOnce(ReceiverReadScope) -> Fut,
        Fut: Future<Output = Result<T, E>>,
    {
        let scope = self
            .execute(session, conversation_id, receiver_id, access_epoch, read)
            .await?;
        source(scope).await.map_err(|_| ReadRefusal::Unverifiable)
    }

    pub async fn execute(
        &self,
        session: &AuthenticatedSession,
        conversation_id: &ConversationId,
        receiver_id: &str,
        access_epoch: u64,
        read: PassiveRead,
    ) -> Result<ReceiverReadScope, ReadRefusal> {
        let (binding, reader) = self
            .binding(session, receiver_id, access_epoch, read)
            .await?;
        let conversation = load_conversation(self.conversations, conversation_id)
            .await
            .map_err(|_| ReadRefusal::Unverifiable)?
            .ok_or(ReadRefusal::WrongOwner)?;
        if let Reader::OwnerPhone(phone) = &reader {
            phone.admit_conversation(&conversation, AccessAction::Read)?;
        } else {
            let held = self
                .share_grants
                .held_capabilities(conversation_id, &binding.receiver_id)
                .await
                .map_err(|_| ReadRefusal::Unverifiable)?;
            let ask = AccessAsk {
                subject: AccessSubject::PairedReader {
                    organization: &binding.organization_id,
                    signed_in_as: session.context().principal_id(),
                    binding_owner: &binding.owner_id,
                    receiver: &binding.receiver_id,
                },
                action: AccessAction::Read,
                resource: AccessResource::of(&conversation),
                held,
                request: RequestShape::default(),
                target: None,
            };
            paired_refusal(self.access_policy.evaluate(&ask), ReadRefusal::WrongOwner)?;
        }
        Ok(ReceiverReadScope {
            owner: binding.owner(),
            receiver_id: binding.receiver_id,
            conversation_id: conversation_id.clone(),
            access_epoch: binding.access_epoch,
        })
    }

    async fn binding(
        &self,
        session: &AuthenticatedSession,
        receiver_id: &str,
        access_epoch: u64,
        read: PassiveRead,
    ) -> Result<(ReceiverBinding, Reader), ReadRefusal> {
        if receiver_id.is_empty() || receiver_id.len() > 128 || access_epoch == 0 {
            return Err(ReadRefusal::InvalidRequest);
        }
        let action_name = self.grants.grant(read).ok_or(ReadRefusal::Unverifiable)?;
        let action = Action::new(action_name).map_err(|_| ReadRefusal::Unverifiable)?;
        match self
            .authorization
            .execute(session, &action, self.gateway)
            .await
        {
            Ok(Decision::Allow) => {}
            Ok(Decision::Deny) => return Err(ReadRefusal::Forbidden),
            Err(error) => return Err(access_refusal(error)),
        }
        let phone = AdmitOwnerPhoneReader {
            purposes: self.owner_phone_purposes,
            holding: self.owner_phone_receivers,
            clock: self.authorization.clock,
            gateway: self.gateway,
            policy: self.owner_phone_policy.clone(),
            access_policy: Some(self.access_policy.clone()),
        }
        .execute(session)
        .await?;
        let (binding, reader) = if let Some(phone) = phone {
            (
                phone.receiver().clone(),
                Reader::OwnerPhone(Box::new(phone)),
            )
        } else {
            let binding = self
                .receivers
                .resolve(session.context().credential_id())
                .await?
                .ok_or(ReadRefusal::Unverifiable)?;
            let reader = Reader::of(Some(&binding));
            (binding, reader)
        };
        if !binding.active {
            return Err(ReadRefusal::Unauthorized);
        }
        if binding.credential_id != *session.context().credential_id()
            || binding.organization_id != *session.context().organization_id()
        {
            return Err(ReadRefusal::Unverifiable);
        }
        if binding.receiver_id != receiver_id {
            return Err(ReadRefusal::WrongReceiver);
        }
        if binding.access_epoch != access_epoch {
            return Err(ReadRefusal::StaleEpoch);
        }
        Ok((binding, reader))
    }
}

fn paired_refusal(decision: AccessDecision, refused: ReadRefusal) -> Result<(), ReadRefusal> {
    match decision {
        AccessDecision::Allow { .. } => Ok(()),
        AccessDecision::Deny(AccessDenial::Unavailable) => Err(ReadRefusal::Unverifiable),
        AccessDecision::Deny(denial) => {
            tracing::debug!(?denial, "a paired party's conversation access was refused");
            Err(refused)
        }
    }
}

pub fn access_refusal(error: AccessError) -> ReadRefusal {
    match error.refusal() {
        None => ReadRefusal::Unverifiable,
        Some(AccessRefusal::Denied) => ReadRefusal::Forbidden,
        Some(
            AccessRefusal::InvalidCredential
            | AccessRefusal::CredentialRevoked
            | AccessRefusal::CredentialExpired
            | AccessRefusal::InactiveMembership
            | AccessRefusal::IdentityMismatch,
        ) => ReadRefusal::Unauthorized,
    }
}
