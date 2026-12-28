use super::metadata_target::load_conversation;
use super::{
    AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource, AccessSubject,
    ConversationAccessPolicyEvaluator, ConversationCaller, ConversationError, ConversationFuture,
    ConversationRepository, OwnerAccess, PairedAccess, PairedParty, PairedRefusal, RequestShape,
    ShareTarget,
};
use crate::application::ReceiverAuthority;
use crate::domain::{
    Capabilities, Capability, Conversation, ReceiverBinding, ShareAccess, ToolPolicy,
};
use nessa_agent_domain::agent_execution::executions::Initiator;
use nessa_agent_ports::agent_execution::sessions::{NoteCandidates, NoteRecord};
use nessa_auth_ports::{application::ports::AccessHold, application::ports::AccessReader};
use nessa_auth_ports::{
    domain::AuthContext, domain::CredentialId, domain::PrincipalId, domain::Resource,
};
use nessa_conversation_core::ConversationId;
use nessa_session_view::fence_capture::FenceCapture;
use nessa_session_view::read_scope::ReadRefusal;
use tokio::sync::watch;

pub const GRANT_LOG_RETAINED: u64 = 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrantLogPlace {
    pub incarnation: String,
    pub position: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrantLogRead {
    pub start: bool,
    pub entries: Vec<GrantLogEntry>,
    pub head: GrantLogPlace,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrantLogEntry {
    pub position: Option<u64>,
    pub conversation_id: String,
    pub held: Option<GrantHeld>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrantHeld {
    pub capabilities: String,
    pub policy_revision: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reader {
    Owner,
    OwnerPhone(Box<super::OwnerPhoneReader>),
    PairedDevice { receiver_id: String },
}

impl Reader {
    pub fn of(binding: Option<&ReceiverBinding>) -> Self {
        match binding {
            Some(binding) => Self::PairedDevice {
                receiver_id: binding.receiver_id.clone(),
            },
            None => Self::Owner,
        }
    }
}

pub async fn binding_of(
    receivers: &dyn ReceiverAuthority,
    context: &AuthContext,
) -> Result<Option<ReceiverBinding>, ReadRefusal> {
    let binding = receivers.resolve(context.credential_id()).await?;
    if let Some(binding) = &binding {
        if !binding.active {
            return Err(ReadRefusal::Unauthorized);
        }
        if binding.credential_id != *context.credential_id()
            || binding.organization_id != *context.organization_id()
        {
            return Err(ReadRefusal::Unverifiable);
        }
    }
    Ok(binding)
}

pub async fn paired_facts(
    conversations: &dyn ConversationRepository,
    grants: &dyn ShareGrants,
    receiver: &str,
    id: &ConversationId,
) -> Result<(Conversation, Option<HeldGrant>), PairedRefusal> {
    let conversation = load_conversation(conversations, id)
        .await
        .map_err(|_| PairedRefusal::Unavailable)?
        .ok_or(PairedRefusal::NotFound)?;
    let held = grants
        .held_grant(id, receiver)
        .await
        .map_err(|_| PairedRefusal::Unavailable)?;
    Ok((conversation, held))
}

pub async fn paired_owner_may(
    conversations: &dyn ConversationRepository,
    grants: &dyn ShareGrants,
    policy: &dyn ConversationAccessPolicyEvaluator,
    binding: &ReceiverBinding,
    signed_in_as: &PrincipalId,
    action: AccessAction,
    id: &ConversationId,
) -> bool {
    let facts = paired_facts(conversations, grants, &binding.receiver_id, id).await;
    let Ok((conversation, held)) = facts else {
        return false;
    };
    let party = PairedParty {
        organization: &binding.organization_id,
        signed_in_as,
        binding_owner: &binding.owner_id,
        receiver: &binding.receiver_id,
    };
    let held = held.map(|held| held.capabilities);
    PairedAccess::new(policy, party)
        .allows(action, &conversation, held)
        .unwrap_or(false)
}

pub async fn note_candidates(
    policy: &dyn ConversationAccessPolicyEvaluator,
    conversations: &dyn ConversationRepository,
    grants: &dyn ShareGrants,
    id: &ConversationId,
    notes: &[NoteRecord],
) -> NoteCandidates {
    let conversation = if notes
        .iter()
        .any(|note| matches!(note.author, Initiator::Grant(_) | Initiator::Shared(_)))
    {
        load_conversation(conversations, id).await.ok().flatten()
    } else {
        None
    };
    let mut candidates = NoteCandidates::default();
    let mut verdicts: Vec<(&str, Option<bool>)> = Vec::new();
    let mut people: Vec<(&str, Option<bool>)> = Vec::new();
    for note in notes {
        let allowed = match &note.author {
            Initiator::Owner => Some(true),
            Initiator::Agent(_) => Some(true),
            Initiator::Shared(person) => {
                match people.iter().find(|(known, _)| *known == person.person()) {
                    Some((_, verdict)) => *verdict,
                    None => {
                        let verdict = conversation.as_ref().and_then(|conversation| {
                            shared_note(policy, conversation, person.person())
                        });
                        people.push((person.person(), verdict));
                        verdict
                    }
                }
            }
            Initiator::Grant(grant) => match verdicts
                .iter()
                .find(|(receiver, _)| *receiver == grant.grant())
            {
                Some((_, verdict)) => *verdict,
                None => {
                    let verdict = match &conversation {
                        Some(conversation) => {
                            deliverable(policy, grants, conversation, grant.grant()).await
                        }
                        None => None,
                    };
                    verdicts.push((grant.grant(), verdict));
                    verdict
                }
            },
        };
        match allowed {
            Some(true) => candidates.authorized.push(note.id.clone()),
            Some(false) => candidates.revoked.push(note.id.clone()),
            None => {}
        }
    }
    candidates
}

fn shared_note(
    policy: &dyn ConversationAccessPolicyEvaluator,
    conversation: &Conversation,
    person: &str,
) -> Option<bool> {
    let person = nessa_auth_ports::domain::PrincipalId::new(person).ok()?;
    match policy.evaluate(&AccessAsk::person(
        AccessAction::Drive,
        conversation,
        conversation.organization(),
        &person,
    )) {
        AccessDecision::Allow { .. } => Some(true),
        AccessDecision::Deny(AccessDenial::Unavailable) => None,
        AccessDecision::Deny(_) => Some(false),
    }
}

async fn deliverable(
    policy: &dyn ConversationAccessPolicyEvaluator,
    grants: &dyn ShareGrants,
    conversation: &Conversation,
    receiver: &str,
) -> Option<bool> {
    let held = grants
        .held_capabilities(conversation.id(), receiver)
        .await
        .ok()?;
    match policy.evaluate(&AccessAsk {
        subject: AccessSubject::GrantHolder { receiver },
        action: AccessAction::NoteDeliver,
        resource: AccessResource::of(conversation),
        held,
        request: RequestShape::default(),
        target: None,
    }) {
        AccessDecision::Allow { .. } => Some(true),
        AccessDecision::Deny(AccessDenial::Unavailable) => None,
        AccessDecision::Deny(_) => Some(false),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrantUse {
    pub conversation_id: ConversationId,
    pub action: &'static str,
    pub command: String,
    pub principal_id: PrincipalId,
    pub receiver_id: String,
    pub policy_revision: u64,
    pub person: Option<PrincipalId>,
    pub request_id: String,
    pub observed_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldGrant {
    pub principal_id: PrincipalId,
    pub person: Option<PrincipalId>,
    pub capabilities: Capabilities,
    pub policy_revision: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    Conversation,
    Directory,
}

impl ResourceKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Conversation => "conversation",
            Self::Directory => "directory",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShareGrant {
    pub conversation_id: ConversationId,
    pub principal_id: PrincipalId,
    pub receiver_id: Option<String>,
    pub credential_id: CredentialId,
    pub access: ShareAccess,
    pub policy_revision: u64,
    pub granted_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShareGrantList {
    pub grants: Vec<ShareGrant>,
    pub change_revision: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShareGrantTransition {
    Grant(ShareAccess),
    Revoke,
}

impl ShareGrantTransition {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Grant(_) => "granted",
            Self::Revoke => "revoked",
        }
    }
}

pub const MAX_POLICY_REVISION: u64 = 9_007_199_254_740_991;

pub const MAX_SHARE_GRANTS_PER_CONVERSATION: i64 = 64;

pub const MAX_DRIVE_GRANTS_PER_CONVERSATION: i64 = 8;

#[derive(Clone)]
pub struct ShareGrantChange {
    pub transition: ShareGrantTransition,
    pub conversation_id: ConversationId,
    pub principal_id: Option<PrincipalId>,
    pub receiver_id: Option<String>,
    pub credential_id: CredentialId,
    pub expected_policy_revision: Option<u64>,
    pub initiator: ConversationCaller,
    pub at_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub struct ShareGrantReceipt {
    pub applied: bool,
    pub policy_revision: Option<u64>,
}

pub trait ShareGrants: Send + Sync {
    fn principal_grant<'a>(
        &'a self,
        id: &'a ConversationId,
        principal: &'a PrincipalId,
    ) -> ConversationFuture<'a, Option<ShareGrant>> {
        Box::pin(async move {
            Ok(self
                .grants(id)
                .await?
                .grants
                .into_iter()
                .find(|grant| &grant.principal_id == principal && grant.receiver_id.is_none()))
        })
    }

    fn principal_conversations(
        &self,
        _principal: PrincipalId,
        _credential: CredentialId,
        _limit: usize,
    ) -> ConversationFuture<'_, Vec<(ConversationId, u64)>> {
        Box::pin(async { Err(ConversationError::Metadata) })
    }

    fn hold_principal_gate<'a>(
        &'a self,
        _id: &'a ConversationId,
        _principal: &'a PrincipalId,
    ) -> ConversationFuture<'a, RevisionHold> {
        Box::pin(async { Err(ConversationError::Metadata) })
    }

    fn hold_principal_revision<'a>(
        &'a self,
        _id: &'a ConversationId,
        _principal: &'a PrincipalId,
        _policy_revision: u64,
    ) -> ConversationFuture<'a, RevisionHold> {
        Box::pin(async { Err(ConversationError::Metadata) })
    }

    fn record_use(&self, _use: GrantUse) -> ConversationFuture<'_, ()> {
        Box::pin(async { Err(ConversationError::Audit) })
    }
    fn held_grant<'a>(
        &'a self,
        id: &'a ConversationId,
        receiver_id: &'a str,
    ) -> ConversationFuture<'a, Option<HeldGrant>>;
    fn held_capabilities<'a>(
        &'a self,
        id: &'a ConversationId,
        receiver_id: &'a str,
    ) -> ConversationFuture<'a, Option<Capabilities>> {
        Box::pin(async move {
            Ok(self
                .held_grant(id, receiver_id)
                .await?
                .map(|held| held.capabilities))
        })
    }
    fn is_granted<'a>(
        &'a self,
        id: &'a ConversationId,
        receiver_id: &'a str,
    ) -> ConversationFuture<'a, bool> {
        Box::pin(async move { Ok(self.held_capabilities(id, receiver_id).await?.is_some()) })
    }
    fn change(&self, change: ShareGrantChange) -> ConversationFuture<'_, ShareGrantReceipt>;
    fn grant_principal_with_credential(
        &self,
        _conversation: ConversationId,
        _access: ShareAccess,
        _expected_policy_revision: Option<u64>,
        _initiator: ConversationCaller,
        _at_ms: u64,
        _credential: AccessHold,
    ) -> ConversationFuture<'_, ShareGrantReceipt> {
        Box::pin(async { Err(ConversationError::Metadata) })
    }
    fn grants<'a>(&'a self, id: &'a ConversationId) -> ConversationFuture<'a, ShareGrantList>;
    fn policy_at<'a>(
        &'a self,
        id: &'a ConversationId,
        receiver_id: &'a str,
        policy_revision: u64,
    ) -> ConversationFuture<'a, Option<ToolPolicy>>;
    fn hold_revision<'a>(
        &'a self,
        id: &'a ConversationId,
        receiver_id: &'a str,
        policy_revision: u64,
    ) -> ConversationFuture<'a, RevisionHold>;
    fn grant_log_changes(&self) -> watch::Receiver<u64> {
        watch::channel(0).1
    }
    fn grant_log_since<'a>(
        &'a self,
        receiver_id: &'a str,
        after: Option<GrantLogPlace>,
    ) -> ConversationFuture<'a, GrantLogRead> {
        let _ = (receiver_id, after);
        Box::pin(async { Err(ConversationError::MethodUnavailable) })
    }
}

#[must_use = "dropping the hold lets a grant change land before the turn is saved"]
pub struct RevisionHold {
    _keep: Option<Box<dyn Send>>,
}

impl RevisionHold {
    pub fn vacant() -> Self {
        Self { _keep: None }
    }

    pub fn held(guard: impl Send + 'static) -> Self {
        Self {
            _keep: Some(Box::new(guard)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GrantedShare {
    pub applied: bool,
    pub policy_revision: u64,
}

pub struct ShareConversation<'a> {
    pub conversations: &'a dyn ConversationRepository,
    pub receivers: &'a dyn ReceiverAuthority,
    pub grants: &'a dyn ShareGrants,
    pub access: &'a dyn AccessReader,
    pub gateway: &'a Resource,
    pub policy: &'a dyn ConversationAccessPolicyEvaluator,
    pub inventory: Option<&'a dyn FenceCapture>,
}

impl ShareConversation<'_> {
    #[allow(clippy::too_many_arguments)]
    pub async fn share(
        &self,
        caller: ConversationCaller,
        id: ConversationId,
        credential: CredentialId,
        capabilities: Capabilities,
        policy: Option<ToolPolicy>,
        expected_policy_revision: Option<u64>,
        at_ms: u64,
    ) -> Result<GrantedShare, ConversationError> {
        caller.actor()?;
        let access =
            ShareAccess::new(capabilities, policy).map_err(|_| ConversationError::InvalidInput)?;
        let conversation = load_conversation(self.conversations, &id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        OwnerAccess::new(self.policy).admit(&conversation, &caller)?;
        let binding = self
            .receivers
            .resolve(&credential)
            .await
            .map_err(|_| ConversationError::Metadata)?
            .filter(|binding| binding.active && binding.credential_id == credential)
            .ok_or(ConversationError::ShareTargetNotPaired)?;
        let target = match self.access.read(&credential).await {
            Ok(snapshot) => snapshot,
            Err(error) if error.is_momentary() => return Err(ConversationError::Metadata),
            Err(_) => return Err(ConversationError::ShareTargetNotPaired),
        };
        let named = &target.credential;
        if named.id() != &credential
            || named.organization_id() != &binding.organization_id
            || named.principal_id() != target.membership.principal_id()
            || named.organization_id() != target.membership.organization_id()
        {
            return Err(ConversationError::ShareTargetNotPaired);
        }
        let ask = AccessAsk {
            subject: AccessSubject::Person {
                organization: &caller.organization_id,
                principal: &caller.principal_id,
                app_namespace: &nessa_auth_ports::domain::AppNamespace::DEFAULT,
            },
            action: AccessAction::Share,
            resource: AccessResource::of(&conversation),
            held: None,
            request: RequestShape::default(),
            target: Some(ShareTarget {
                organization: &binding.organization_id,
                binding_owner: &binding.owner_id,
                grants: named.grants(),
                gateway: self.gateway,
            }),
        };
        match self.policy.evaluate(&ask) {
            AccessDecision::Allow { .. } => {}
            AccessDecision::Deny(AccessDenial::Unavailable) => {
                return Err(ConversationError::Metadata)
            }
            AccessDecision::Deny(denial) => {
                tracing::debug!(?denial, "a share was refused");
                return Err(ConversationError::ShareTargetNotPaired);
            }
        }
        if access.capabilities().contains(Capability::Comment) {
            let mut policies = Vec::new();
            let mut denied = false;
            let actions = [AccessAction::Comment, AccessAction::Drive];
            for action in actions {
                if action == AccessAction::Drive
                    && !access.capabilities().contains(Capability::Drive)
                {
                    continue;
                }
                let grant_ask = AccessAsk {
                    subject: AccessSubject::PairedReader {
                        organization: &binding.organization_id,
                        signed_in_as: named.principal_id(),
                        binding_owner: &binding.owner_id,
                        receiver: &binding.receiver_id,
                    },
                    action,
                    resource: AccessResource::of(&conversation),
                    held: Some(access.capabilities()),
                    request: RequestShape::default(),
                    target: None,
                };
                match self.policy.evaluate(&grant_ask) {
                    AccessDecision::Allow { .. } => {}
                    AccessDecision::Deny(AccessDenial::Unavailable) => {
                        return Err(ConversationError::Metadata)
                    }
                    AccessDecision::Deny(AccessDenial::Forbidden { policies: ids }) => {
                        denied = true;
                        policies.extend(ids);
                    }
                    AccessDecision::Deny(AccessDenial::NotPermitted) => denied = true,
                }
            }
            if denied {
                policies.sort();
                policies.dedup();
                return Err(ConversationError::CapabilitiesRefused { policies });
            }
        }
        let receipt = self
            .grants
            .change(ShareGrantChange {
                transition: ShareGrantTransition::Grant(access),
                conversation_id: id,
                principal_id: Some(named.principal_id().clone()),
                receiver_id: Some(binding.receiver_id),
                credential_id: credential,
                expected_policy_revision,
                initiator: caller,
                at_ms,
            })
            .await?;
        if let Some(inventory) = self.inventory {
            if let Err(error) = inventory.capture().await {
                tracing::warn!(
                    ?error,
                    "the deletion inventory was not updated after a share"
                );
            }
        }
        let Some(policy_revision) = receipt.policy_revision else {
            tracing::error!("the share grant store answered a grant with no policy revision");
            return Err(ConversationError::Metadata);
        };
        Ok(GrantedShare {
            applied: receipt.applied,
            policy_revision,
        })
    }

    pub async fn unshare(
        &self,
        caller: ConversationCaller,
        id: ConversationId,
        credential: CredentialId,
        expected_policy_revision: Option<u64>,
        at_ms: u64,
    ) -> Result<bool, ConversationError> {
        caller.actor()?;
        let applied = self
            .grants
            .change(ShareGrantChange {
                transition: ShareGrantTransition::Revoke,
                conversation_id: id,
                principal_id: None,
                receiver_id: None,
                credential_id: credential,
                expected_policy_revision,
                initiator: caller,
                at_ms,
            })
            .await?
            .applied;
        if let Some(inventory) = self.inventory {
            if let Err(error) = inventory.capture().await {
                tracing::warn!(
                    ?error,
                    "the deletion inventory was not updated after an unshare"
                );
            }
        }
        Ok(applied)
    }

    pub async fn shares(
        &self,
        caller: &ConversationCaller,
        id: &ConversationId,
    ) -> Result<ShareGrantList, ConversationError> {
        self.owner_of(caller, id).await?;
        self.grants.grants(id).await
    }

    async fn owner_of(
        &self,
        caller: &ConversationCaller,
        id: &ConversationId,
    ) -> Result<(), ConversationError> {
        caller.actor()?;
        let conversation = load_conversation(self.conversations, id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        OwnerAccess::new(self.policy).admit_to(
            AccessAction::Shares,
            &conversation,
            &caller.organization_id,
            &caller.principal_id,
        )?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../tests/conversation/note_candidates.rs"]
mod note_candidate_tests;
