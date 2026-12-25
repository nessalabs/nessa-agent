use super::super::{
    AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource, AccessSubject,
    ConversationCaller, ConversationError, ConversationService,
};
use crate::application::metadata_target::load_conversation;
use crate::application::RequestShape;
use crate::application::{
    HeldOrgLink, OrgLinkShares, OrgLinkStore, ReceivedCursor, ResourceShare, ResourceShareChange,
    ResourceShareTransition, ResourceShares, ShareAnswer, ShareAsk, SharedTarget,
    MAX_RECEIVED_PAGE,
};
use crate::domain::ChannelId;
use nessa_auth::application::org_link::OrgLink;
use nessa_auth::application::resource_shares::SharedKind;
use nessa_auth::domain::{AppNamespace, OwnerRef, PrincipalId};
use nessa_conversation_core::ConversationId;
use std::future::Future;
use std::sync::Arc;

#[derive(Debug)]
pub enum LinkOrgError<E> {
    Refused(E),
    Store(ConversationError),
}

impl ConversationService {
    pub fn bind_resource_shares(&self, shares: Arc<dyn ResourceShares>) {
        let _ = self.inner.sharing.resource_shares.set(shares);
    }

    pub fn bind_org_links(&self, links: Arc<dyn OrgLinkStore>) {
        let _ = self.inner.sharing.org_links.set(links);
    }

    fn org_links(&self) -> Result<&Arc<dyn OrgLinkStore>, ConversationError> {
        self.inner
            .sharing
            .org_links
            .get()
            .ok_or(ConversationError::Metadata)
    }

    pub async fn org_link(&self) -> Result<Option<OrgLink>, ConversationError> {
        self.org_links()?.org_link().await
    }

    pub async fn held_org_link(&self) -> Result<Option<HeldOrgLink>, ConversationError> {
        self.org_links()?.held_org_link().await
    }

    pub async fn org_link_shares(
        &self,
        at_ms: u64,
        most: usize,
    ) -> Result<Option<OrgLinkShares>, ConversationError> {
        self.org_links()?.org_link_shares(at_ms, most).await
    }

    pub async fn link_org<E>(
        &self,
        decide: impl FnOnce(Option<&OrgLink>) -> Result<OrgLink, E>,
        by: &PrincipalId,
        at_ms: u64,
    ) -> Result<OrgLink, LinkOrgError<E>> {
        let links = self.org_links().map_err(LinkOrgError::Store)?;
        let _writing = Arc::clone(&self.inner.sharing.share_guard)
            .write_owned()
            .await;
        let held = links.org_link().await.map_err(LinkOrgError::Store)?;
        let link = decide(held.as_ref()).map_err(LinkOrgError::Refused)?;
        links
            .link_org(link.clone(), by, at_ms)
            .await
            .map_err(LinkOrgError::Store)?;
        Ok(link)
    }

    pub async fn unlink_org(
        &self,
        by: &PrincipalId,
        at_ms: u64,
    ) -> Result<usize, ConversationError> {
        let links = self.org_links()?;
        let _steady = self.inner.owner_moves.steady().await;
        let _writing = Arc::clone(&self.inner.sharing.share_guard)
            .write_owned()
            .await;
        let removed = links.unlink_org(by, at_ms).await?;
        self.stop_unshared_turns(true).await;
        drop(_writing);
        self.shared_turns_changed();
        Ok(removed)
    }

    pub fn wake_shared_turns(&self) {
        self.shared_turns_changed();
    }

    pub fn bind_issue_shares(&self, issues: Arc<dyn crate::application::IssueShareAdmission>) {
        let _ = self.inner.sharing.issue_shares.set(issues);
    }

    fn resource_shares(&self) -> Result<&Arc<dyn ResourceShares>, ConversationError> {
        self.inner
            .sharing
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
        grantee: Option<&OwnerRef>,
    ) -> Result<(), ConversationError> {
        let request = RequestShape {
            grantee,
            ..RequestShape::default()
        };
        match kind {
            SharedKind::Conversation => {
                let id = ConversationId::new(id).map_err(|_| ConversationError::NotFound)?;
                let conversation = load_conversation(self.inner.metadata.as_ref(), &id)
                    .await?
                    .ok_or(ConversationError::NotFound)?;
                self.access().admit_asking(
                    action,
                    &conversation,
                    &caller.organization_id,
                    &caller.principal_id,
                    request,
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
                        made_for: channel.made_for_app(),
                    },
                    held: None,
                    request,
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
                    .sharing
                    .issue_shares
                    .get()
                    .ok_or(ConversationError::NotFound)?;
                issues
                    .admit_issue_share(&caller.organization_id, &caller.principal_id, id, grantee)
                    .await
            }
        }
    }

    /// Changes one share for `caller`, in this order: the caller may grant
    /// or manage the resource; a request already made answers its stored
    /// receipt; only then is a new change checked (`subject_eligible` says
    /// a grant's subject is an active person or a live team) and written.
    /// Cedar decides who may grant to whom: the grant's subject is in its
    /// request (`context.request.grantee`). Every check that holds
    /// only for a new change comes after the replay, so a retry answers what
    /// the first request did whatever changed since.
    pub async fn share_change(
        &self,
        caller: &ConversationCaller,
        ask: ShareAsk,
        at_ms: u64,
        subject_eligible: impl Future<Output = Result<bool, ConversationError>>,
    ) -> Result<ShareAnswer, ConversationError> {
        caller.actor()?;
        let granting = matches!(ask.transition, ResourceShareTransition::Grant { .. });
        let action = if granting {
            AccessAction::ShareGrant
        } else {
            AccessAction::ShareManage
        };
        let _steady = self.inner.owner_moves.steady().await;
        let grantee = granting.then_some(&ask.subject);
        self.admit_share(caller, action, ask.kind, &ask.id, grantee)
            .await?;
        let target = SharedTarget {
            organization: caller.organization_id.clone(),
            kind: ask.kind,
            id: ask.id,
        };
        let shares = self.resource_shares()?;
        if let Some(receipt) = shares
            .replayed(&target, &caller.principal_id, &caller.action_id)
            .await?
        {
            return Ok(ShareAnswer::Done(receipt));
        }
        if granting && !subject_eligible.await? {
            return Ok(ShareAnswer::SubjectNotFound);
        }
        // The write side waits out every shared call being checked, and
        // every turn the write ends is stopped before the next check reads.
        let _writing = Arc::clone(&self.inner.sharing.share_guard)
            .write_owned()
            .await;
        let receipt = shares
            .change_share(ResourceShareChange {
                target,
                subject: ask.subject,
                transition: ask.transition,
                expected_revision: ask.expected_revision,
                initiator: caller.principal_id.clone(),
                request: caller.action_id.clone(),
                at_ms,
                enterprise_subject: ask.enterprise_subject,
            })
            .await?;
        if receipt.applied {
            self.stop_unshared_turns(true).await;
        }
        drop(_writing);
        self.shared_turns_changed();
        Ok(ShareAnswer::Done(receipt))
    }

    pub async fn has_live_share_for_subject(
        &self,
        organization: &nessa_auth::domain::OrganizationId,
        subjects: &[OwnerRef],
        now_ms: u64,
    ) -> Result<bool, ConversationError> {
        if subjects.is_empty() {
            return Ok(false);
        }
        let shares = self.resource_shares()?;
        let mut after: Option<ReceivedCursor> = None;
        loop {
            let rows = shares
                .shared_with(organization, subjects, after.as_ref(), 64)
                .await?;
            if rows
                .iter()
                .any(|row| row.ends_at_ms.is_none_or(|ends| ends > now_ms))
            {
                return Ok(true);
            }
            if rows.len() < 64 {
                return Ok(false);
            }
            let Some(last) = rows.last() else {
                return Ok(false);
            };
            after = Some(ReceivedCursor {
                kind: last.target.kind,
                id: last.target.id.clone(),
                subject: last.subject.clone(),
            });
        }
    }

    pub async fn live_org_qualified_share_subjects(
        &self,
        organization: &nessa_auth::domain::OrganizationId,
        now_ms: u64,
    ) -> Result<Vec<crate::application::OrgQualifiedShareSubject>, ConversationError> {
        self.resource_shares()?
            .live_org_qualified_subjects(organization, now_ms)
            .await
    }

    pub async fn shares_on(
        &self,
        caller: &ConversationCaller,
        kind: SharedKind,
        id: String,
    ) -> Result<Vec<ResourceShare>, ConversationError> {
        self.admit_share(caller, AccessAction::ShareList, kind, &id, None)
            .await?;
        let target = SharedTarget {
            organization: caller.organization_id.clone(),
            kind,
            id,
        };
        self.resource_shares()?.shares_of(&target).await
    }

    /// Who owns the shared work now, what it is called, and a shared
    /// project's lead chat: what a share's view says beside the share.
    /// `None` when the work is gone or is not the share's organization's.
    ///
    /// # Errors
    /// `Unavailable` or `Storage` when it could not be read.
    pub async fn shared_work(
        &self,
        target: &SharedTarget,
    ) -> Result<Option<SharedWork>, ConversationError> {
        let work = match target.kind {
            SharedKind::Conversation => {
                let Ok(id) = ConversationId::new(&target.id) else {
                    return Ok(None);
                };
                match load_conversation(self.inner.metadata.as_ref(), &id).await? {
                    Some(conversation) if conversation.deletion().is_none() => Some(SharedWork {
                        owner: conversation.owner().clone(),
                        title: self.title(&id).await,
                        lead: None,
                    }),
                    _ => None,
                }
            }
            SharedKind::Channel => {
                let Ok(id) = ChannelId::new(&target.id) else {
                    return Ok(None);
                };
                match self.channel_store() {
                    Some(store) => store.get(&id).await?.map(|channel| SharedWork {
                        owner: channel.owner().clone(),
                        title: Some(channel.name().as_str().to_owned()),
                        lead: channel
                            .coordinator_on()
                            .then(|| channel.coordinator_id().to_string()),
                    }),
                    None => None,
                }
            }
            SharedKind::Issue => match self.inner.sharing.issue_shares.get() {
                Some(issues) => issues
                    .shared_issue(&target.organization, &target.id)
                    .await?
                    .map(|(owner, title)| SharedWork {
                        owner,
                        title: Some(title),
                        lead: None,
                    }),
                None => None,
            },
        };
        Ok(work.filter(|work| work.owner.organization() == &target.organization))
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
        let Some(groups) = self.group_closure() else {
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

/// The shared work as a share's view names it, read at that answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedWork {
    pub owner: nessa_auth::domain::Owner,
    /// A chat's title, a project's name or an issue's title.
    pub title: Option<String>,
    /// A shared project's lead chat, while its lead is on.
    pub lead: Option<String>,
}
