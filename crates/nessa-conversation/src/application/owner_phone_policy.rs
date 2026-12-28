use super::{
    AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource, AccessSubject,
    ConversationAccessPolicyEvaluator, RequestShape,
};
use crate::domain::{Conversation, ReceiverBinding};
use nessa_auth_pairing::{
    application::pairing::OwnerPhonePurpose, application::pairing::OwnerPhonePurposeSource,
};
use nessa_auth_ports::{
    application::ports::AccessError, application::ports::Clock,
    application::session::AuthenticatedSession, domain::AppNamespace, domain::AuthContext,
    domain::Owner, domain::Resource,
};
use nessa_session_view::read_scope::ReadRefusal;
use std::{future::Future, pin::Pin, sync::Arc};

#[derive(Clone)]
pub struct OwnerPhoneReader {
    context: AuthContext,
    purpose: Arc<OwnerPhonePurpose>,
    receiver: ReceiverBinding,
    gateway: Resource,
    policy: Arc<dyn OwnerPhonePolicyEvaluator>,
    access_policy: Arc<dyn ConversationAccessPolicyEvaluator>,
}
impl OwnerPhoneReader {
    pub fn new(
        context: AuthContext,
        purpose: OwnerPhonePurpose,
        receiver: ReceiverBinding,
        gateway: Resource,
        policy: Arc<dyn OwnerPhonePolicyEvaluator>,
        access_policy: Arc<dyn ConversationAccessPolicyEvaluator>,
    ) -> Self {
        Self {
            context,
            purpose: Arc::new(purpose),
            receiver,
            gateway,
            policy,
            access_policy,
        }
    }

    pub fn receiver(&self) -> &ReceiverBinding {
        &self.receiver
    }

    pub fn admit_conversation(
        &self,
        conversation: &Conversation,
        action: AccessAction,
    ) -> Result<(), ReadRefusal> {
        self.admit_access(action, AccessResource::of(conversation))
    }

    pub fn admit_catalogue(&self, owner: &Owner, action: AccessAction) -> Result<(), ReadRefusal> {
        self.admit_access(
            action,
            AccessResource::Catalogue {
                owner,
                app_namespace: self.context.app_namespace(),
            },
        )
    }

    pub fn admit_entry(
        &self,
        owner: &Owner,
        app_namespace: &AppNamespace,
        deleted: bool,
    ) -> Result<(), ReadRefusal> {
        self.admit_access(
            AccessAction::Locate,
            AccessResource::Conversation {
                id: None,
                owner,
                app_namespace,
                deleted,
                created_by: None,
                project_lead: None,
                asked_of: None,
                agent: None,
                made_for: None,
                full_access: false,
                decision_helper: false,
            },
        )
    }

    fn admit_access(
        &self,
        action: AccessAction,
        resource: AccessResource<'_>,
    ) -> Result<(), ReadRefusal> {
        let ask = AccessAsk {
            subject: AccessSubject::Person {
                organization: self.context.organization_id(),
                principal: self.context.principal_id(),
                app_namespace: self.context.app_namespace(),
            },
            action,
            resource,
            held: None,
            request: RequestShape::default(),
            target: None,
        };
        match self.access_policy.evaluate(&ask) {
            AccessDecision::Allow { .. } => Ok(()),
            AccessDecision::Deny(AccessDenial::Unavailable) => Err(ReadRefusal::Unverifiable),
            AccessDecision::Deny(denial) => {
                tracing::debug!(
                    action = action.name(),
                    ?denial,
                    "conversation access refused"
                );
                Err(ReadRefusal::WrongOwner)
            }
        }
    }

    pub fn admit_operation(&self, operation: OwnerPhoneOperation<'_>) -> Result<(), ReadRefusal> {
        let operation_name = operation.name();
        const MAX_METHOD_TRACE_BYTES: usize = 256;
        let original_method = match &operation {
            OwnerPhoneOperation::ProductMethod { method, .. } => Some(*method),
            _ => None,
        };
        let method = original_method.map(|value| {
            let mut end = value.len().min(MAX_METHOD_TRACE_BYTES);
            while !value.is_char_boundary(end) {
                end -= 1;
            }
            &value[..end]
        });
        let method_bytes = original_method.map(str::len);
        let method_truncated = original_method
            .zip(method)
            .is_some_and(|(original, shown)| original.len() != shown.len());
        match self.policy.evaluate(OwnerPhonePolicyFacts {
            gateway: &self.gateway,
            context: &self.context,
            purpose: &self.purpose,
            receiver: &self.receiver,
            operation,
        }) {
            Ok(OwnerPhoneDecision::Allow { .. }) => Ok(()),
            Ok(OwnerPhoneDecision::Deny { mut rules }) => {
                rules.sort();
                rules.dedup();
                let outcome = if rules.is_empty() {
                    "default_deny"
                } else {
                    "policy_deny"
                };
                tracing::debug!(outcome, operation = operation_name, ?method, ?method_bytes, method_truncated, ?rules,
                    credential = %self.context.credential_id().as_str(), receiver = %self.receiver.receiver_id,
                    owner = %self.context.principal_id().as_str(), organization = %self.context.organization_id().as_str(),
                    gateway = %self.gateway.id().as_str(), "owner phone purpose refused");
                Err(ReadRefusal::WrongOwner)
            }
            Err(error) => {
                tracing::error!(outcome = "policy_error", operation = operation_name, ?method, ?method_bytes, method_truncated, ?error,
                    credential = %self.context.credential_id().as_str(), receiver = %self.receiver.receiver_id,
                    owner = %self.context.principal_id().as_str(), organization = %self.context.organization_id().as_str(),
                    gateway = %self.gateway.id().as_str(), "owner phone purpose could not be decided");
                Err(ReadRefusal::Unverifiable)
            }
        }
    }
}
impl std::fmt::Debug for OwnerPhoneReader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OwnerPhoneReader")
            .field("context", &self.context)
            .field("receiver", &self.receiver)
            .finish_non_exhaustive()
    }
}
impl PartialEq for OwnerPhoneReader {
    fn eq(&self, other: &Self) -> bool {
        self.context == other.context
            && self.receiver == other.receiver
            && self.gateway == other.gateway
            && self.purpose.credential() == other.purpose.credential()
            && self.purpose.receiver() == other.purpose.receiver()
            && self.purpose.paired_epoch() == other.purpose.paired_epoch()
            && self.purpose.owner() == other.purpose.owner()
            && self.purpose.organization() == other.purpose.organization()
            && self.purpose.membership() == other.purpose.membership()
            && self.purpose.audience() == other.purpose.audience()
            && Arc::ptr_eq(&self.policy, &other.policy)
            && Arc::ptr_eq(&self.access_policy, &other.access_policy)
    }
}
impl Eq for OwnerPhoneReader {}

pub struct AdmitOwnerPhoneReader<'a> {
    pub purposes: &'a dyn OwnerPhonePurposeSource,
    pub holding: Option<&'a dyn OwnerPhoneReceiverAuthority>,
    pub clock: &'a dyn Clock,
    pub gateway: &'a Resource,
    pub policy: Arc<dyn OwnerPhonePolicyEvaluator>,
    pub access_policy: Option<Arc<dyn ConversationAccessPolicyEvaluator>>,
}
impl AdmitOwnerPhoneReader<'_> {
    pub async fn execute(
        &self,
        session: &AuthenticatedSession,
    ) -> Result<Option<OwnerPhoneReader>, ReadRefusal> {
        let Some(purpose) = self
            .purposes
            .owner_phone_purpose(session, self.clock)
            .await
            .map_err(super::passive_read::access_refusal)?
        else {
            return Ok(None);
        };
        let access_policy = self
            .access_policy
            .as_ref()
            .ok_or(ReadRefusal::Unverifiable)?;
        let receiver = self
            .holding
            .ok_or(ReadRefusal::Unverifiable)?
            .holding(&purpose)
            .await?
            .ok_or(ReadRefusal::Unauthorized)?;
        let reader = OwnerPhoneReader::new(
            session.context().clone(),
            purpose,
            receiver,
            self.gateway.clone(),
            self.policy.clone(),
            access_policy.clone(),
        );
        reader.admit_operation(OwnerPhoneOperation::Linkage)?;
        Ok(Some(reader))
    }
}

pub trait OwnerPhoneReceiverAuthority: Send + Sync {
    fn holding<'a>(
        &'a self,
        purpose: &'a OwnerPhonePurpose,
    ) -> Pin<Box<dyn Future<Output = Result<Option<ReceiverBinding>, ReadRefusal>> + Send + 'a>>;
}

#[derive(Clone, Copy, Debug)]
pub enum OwnerPhoneOperation<'a> {
    Linkage,
    ProductMethod {
        method: &'a str,
        published_action: Option<&'a str>,
    },
    Creation {
        requested_mode: Option<&'a str>,
        default_mode: &'a str,
    },
    SubmissionInput {
        linked_files: usize,
    },
    Remember,
}

impl OwnerPhoneOperation<'_> {
    fn name(&self) -> &'static str {
        match self {
            Self::Linkage => "phone.context",
            Self::ProductMethod { .. } => "product.request",
            Self::Creation { .. } => "sessions.create",
            Self::SubmissionInput { .. } => "conversation.input",
            Self::Remember => "conversation.remember",
        }
    }
}

pub struct OwnerPhonePolicyFacts<'a> {
    pub gateway: &'a Resource,
    pub context: &'a AuthContext,
    pub purpose: &'a OwnerPhonePurpose,
    pub receiver: &'a ReceiverBinding,
    pub operation: OwnerPhoneOperation<'a>,
}

pub enum OwnerPhoneDecision {
    Allow { rules: Vec<String> },
    Deny { rules: Vec<String> },
}

pub trait OwnerPhonePolicyEvaluator: Send + Sync {
    fn evaluate(&self, facts: OwnerPhonePolicyFacts<'_>)
        -> Result<OwnerPhoneDecision, AccessError>;
}
