use super::{
    AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource, AccessSubject,
    ConversationCaller, ConversationError, ConversationService,
};
use crate::application::metadata_target::load_conversation;
use crate::application::RequestShape;
use crate::application::{
    ReceivedCursor, ResourceShare, ResourceShareChange, ResourceShareReceipt,
    ResourceShareTransition, ResourceShares, ShareAsk, SharedTarget, MAX_RECEIVED_PAGE,
};
use crate::domain::ChannelId;
use nessa_auth::application::resource_shares::SharedKind;
use nessa_auth::domain::{AppNamespace, OwnerRef};
use nessa_protocol::conversation::domain::ConversationId;
use std::sync::Arc;

impl ConversationService {
    pub fn bind_resource_shares(&self, shares: Arc<dyn ResourceShares>) {
        let _ = self.inner.resource_shares.set(shares);
    }

    pub fn bind_issue_shares(&self, issues: Arc<dyn crate::application::IssueShareAdmission>) {
        let _ = self.inner.issue_shares.set(issues);
    }

    fn resource_shares(&self) -> Result<&Arc<dyn ResourceShares>, ConversationError> {
        self.inner
            .resource_shares
            .get()
            .ok_or(ConversationError::Metadata)
    }

    async fn admit_share(
        &self,
        caller: &ConversationCaller,
        action: AccessAction,
        kind: SharedKind,
        id: &str,
    ) -> Result<(), ConversationError> {
        match kind {
            SharedKind::Conversation => {
                let id = ConversationId::new(id).map_err(|_| ConversationError::NotFound)?;
                let conversation = load_conversation(self.inner.metadata.as_ref(), &id)
                    .await?
                    .ok_or(ConversationError::NotFound)?;
                self.access().admit_to(
                    action,
                    &conversation,
                    &caller.organization_id,
                    &caller.principal_id,
                )?;
                Ok(())
            }
            SharedKind::Channel => {
                let id = ChannelId::new(id).map_err(|_| ConversationError::NotFound)?;
                let store = self.channel_store().ok_or(ConversationError::NotFound)?;
                let channel = store
                    .get(&id)
                    .await?
                    .filter(|channel| channel.owner().organization() == &caller.organization_id)
                    .ok_or(ConversationError::NotFound)?;
                let ask = AccessAsk {
                    subject: AccessSubject::Person {
                        organization: &caller.organization_id,
                        principal: &caller.principal_id,
                        app_namespace: &AppNamespace::DEFAULT,
                    },
                    action,
                    resource: AccessResource::Channel {
                        id: Some(&id),
                        owner: channel.owner(),
                    },
                    held: None,
                    request: RequestShape::default(),
                    target: None,
                };
                match self.inner.access_policy.evaluate(&ask) {
                    AccessDecision::Allow { .. } => Ok(()),
                    AccessDecision::Deny(AccessDenial::Unavailable) => {
                        Err(ConversationError::Metadata)
                    }
                    AccessDecision::Deny(_) => Err(ConversationError::NotFound),
                }
            }
            SharedKind::Issue => {
                let issues = self
                    .inner
                    .issue_shares
                    .get()
                    .ok_or(ConversationError::NotFound)?;
                issues
                    .admit_issue_share(&caller.organization_id, &caller.principal_id, id)
                    .await
            }
        }
    }

    pub async fn share_change(
        &self,
        caller: &ConversationCaller,
        ask: ShareAsk,
        at_ms: u64,
    ) -> Result<ResourceShareReceipt, ConversationError> {
        caller.actor()?;
        let action = match &ask.transition {
            ResourceShareTransition::Grant { ends_at_ms, .. } => {
                if ends_at_ms.is_some_and(|ends| ends <= at_ms) {
                    return Err(ConversationError::InvalidInput);
                }
                AccessAction::ShareGrant
            }
            ResourceShareTransition::Revoke => AccessAction::ShareManage,
        };
        if ask.subject.as_person() == Some(&caller.principal_id) {
            return Err(ConversationError::InvalidInput);
        }
        self.admit_share(caller, action, ask.kind, &ask.id).await?;
        self.resource_shares()?
            .change_share(ResourceShareChange {
                target: SharedTarget {
                    organization: caller.organization_id.clone(),
                    kind: ask.kind,
                    id: ask.id,
                },
                subject: ask.subject,
                transition: ask.transition,
                expected_revision: ask.expected_revision,
                initiator: caller.principal_id.clone(),
                request: caller.action_id.clone(),
                at_ms,
            })
            .await
    }

    pub async fn shares_on(
        &self,
        caller: &ConversationCaller,
        kind: SharedKind,
        id: String,
    ) -> Result<Vec<ResourceShare>, ConversationError> {
        self.admit_share(caller, AccessAction::ShareManage, kind, &id)
            .await?;
        let target = SharedTarget {
            organization: caller.organization_id.clone(),
            kind,
            id,
        };
        self.resource_shares()?.shares_of(&target).await
    }

    /// # Errors
    /// `Unavailable` or `Storage` when it could not be read.
    pub async fn shared_owner(
        &self,
        target: &SharedTarget,
    ) -> Result<Option<nessa_auth::domain::Owner>, ConversationError> {
        let owner = match target.kind {
            SharedKind::Conversation => {
                let Ok(id) = ConversationId::new(&target.id) else {
                    return Ok(None);
                };
                load_conversation(self.inner.metadata.as_ref(), &id)
                    .await?
                    .map(|conversation| conversation.owner().clone())
            }
            SharedKind::Channel => {
                let Ok(id) = ChannelId::new(&target.id) else {
                    return Ok(None);
                };
                match self.channel_store() {
                    Some(store) => store.get(&id).await?.map(|channel| channel.owner().clone()),
                    None => None,
                }
            }
            SharedKind::Issue => match self.inner.issue_shares.get() {
                Some(issues) => issues.issue_owner(&target.organization, &target.id).await?,
                None => None,
            },
        };
        Ok(owner.filter(|owner| owner.organization() == &target.organization))
    }

    /// Whether `principal` is an active person of `organization` now. With
    /// no membership registry bound there is no one to share with.
    ///
    /// # Errors
    /// `Unavailable` when the registry could not be read.
    pub fn share_subject_active(
        &self,
        organization: &nessa_auth::domain::OrganizationId,
        principal: &nessa_auth::domain::PrincipalId,
    ) -> Result<bool, ConversationError> {
        let Some(groups) = self.inner.group_closure.get() else {
            return Ok(false);
        };
        match groups.closure(organization, principal) {
            Ok(_) => Ok(true),
            Err(
                nessa_auth::application::ports::AccessError::Denied
                | nessa_auth::application::ports::AccessError::InactiveMembership,
            ) => Ok(false),
            Err(_) => Err(ConversationError::Unavailable),
        }
    }

    pub async fn shares_received(
        &self,
        caller: &ConversationCaller,
        after: Option<ReceivedCursor>,
    ) -> Result<Vec<ResourceShare>, ConversationError> {
        let subjects = self
            .reached_owners(caller, caller.owner())?
            .into_iter()
            .map(|owner| owner.subject().clone())
            .collect::<Vec<OwnerRef>>();
        self.resource_shares()?
            .shared_with(
                &caller.organization_id,
                &subjects,
                after.as_ref(),
                MAX_RECEIVED_PAGE,
            )
            .await
    }
}
