use super::ConversationFuture;
use nessa_auth::application::org_link::OrgLink;
use nessa_auth::application::resource_shares::{ShareRole, SharedKind};
use nessa_auth::domain::{OrganizationId, Owner, OwnerRef, PrincipalId};

pub const MAX_RESOURCE_SHARES: i64 = 64;
pub const MAX_RECEIVED_PAGE: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedTarget {
    pub organization: OrganizationId,
    pub kind: SharedKind,
    pub id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResourceShareTransition {
    Grant {
        role: ShareRole,
        ends_at_ms: Option<u64>,
    },
    Revoke,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShareAsk {
    pub kind: SharedKind,
    pub id: String,
    pub subject: OwnerRef,
    pub transition: ResourceShareTransition,
    pub expected_revision: Option<u64>,
    pub enterprise_subject: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceShareChange {
    pub target: SharedTarget,
    pub subject: OwnerRef,
    pub transition: ResourceShareTransition,
    pub expected_revision: Option<u64>,
    pub initiator: PrincipalId,
    pub request: String,
    pub at_ms: u64,
    pub enterprise_subject: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub struct ResourceShareReceipt {
    pub applied: bool,
    pub revision: Option<u64>,
}

/// What a share change answered: the receipt of the change (a stored one
/// for a request already made), or, for a new grant, that its subject is
/// not someone a share can name now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub enum ShareAnswer {
    Done(ResourceShareReceipt),
    SubjectNotFound,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceShare {
    pub target: SharedTarget,
    pub subject: OwnerRef,
    pub role: ShareRole,
    pub ends_at_ms: Option<u64>,
    pub shared_by: PrincipalId,
    pub shared_at_ms: u64,
    pub revision: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReceivedCursor {
    pub kind: SharedKind,
    pub id: String,
    pub subject: OwnerRef,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrgQualifiedShareSubject {
    pub subject: OwnerRef,
    pub max_sequence: u64,
    pub live: bool,
}

pub trait ResourceShares: Send + Sync {
    fn change_share(
        &self,
        change: ResourceShareChange,
    ) -> ConversationFuture<'_, ResourceShareReceipt>;

    /// The receipt `initiator`'s `request` on `target` already answered.
    fn replayed<'a>(
        &'a self,
        target: &'a SharedTarget,
        initiator: &'a PrincipalId,
        request: &'a str,
    ) -> ConversationFuture<'a, Option<ResourceShareReceipt>>;

    fn shares_of<'a>(
        &'a self,
        target: &'a SharedTarget,
    ) -> ConversationFuture<'a, Vec<ResourceShare>>;

    fn shared_with<'a>(
        &'a self,
        organization: &'a OrganizationId,
        subjects: &'a [OwnerRef],
        after: Option<&'a ReceivedCursor>,
        limit: usize,
    ) -> ConversationFuture<'a, Vec<ResourceShare>>;

    fn live_org_qualified_subjects<'a>(
        &'a self,
        organization: &'a OrganizationId,
        now_ms: u64,
    ) -> ConversationFuture<'a, Vec<OrgQualifiedShareSubject>>;
}

pub trait IssueShareAdmission: Send + Sync {
    /// # Errors
    /// `NotFound` when there is no such issue in the organization or the
    /// person may not share it; `Unavailable` when it could not be decided.
    fn admit_issue_share<'a>(
        &'a self,
        organization: &'a OrganizationId,
        principal: &'a PrincipalId,
        issue: &'a str,
        grantee: Option<&'a nessa_auth::domain::OwnerRef>,
    ) -> ConversationFuture<'a, ()>;

    /// Who owns `issue` and its title now.
    ///
    /// # Errors
    /// `Unavailable` when the store could not be read.
    fn shared_issue<'a>(
        &'a self,
        organization: &'a OrganizationId,
        issue: &'a str,
    ) -> ConversationFuture<'a, Option<(nessa_auth::domain::Owner, String)>>;
}

/// What an agent runs on, as the gateway would launch it now: a provider API
/// key, or a sign-in of the gateway's owner (a personal subscription). A
/// share's use is asked with it, so a teammate never drives a chat on its
/// owner's subscription.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentBilling {
    ApiKey,
    Subscription,
}

impl AgentBilling {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ApiKey => "api_key",
            Self::Subscription => "subscription",
        }
    }
}

pub trait AgentBillings: Send + Sync {
    fn billing(
        &self,
        conversation: Option<&nessa_protocol::conversation::domain::ConversationId>,
        owner: &Owner,
        agent: nessa_protocol::agents::AgentId,
    ) -> Result<AgentBilling, nessa_auth::application::ports::AccessError>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldOrgLink {
    pub link: OrgLink,
    pub linked_by: PrincipalId,
}

/// The link and, read with it, the linked organization's people and teams
/// that hold a live share here, each once, at most `most`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrgLinkShares {
    pub link: OrgLink,
    pub shared_with: Vec<nessa_auth::domain::OwnerRef>,
    pub complete: bool,
}

pub trait OrgLinkStore: Send + Sync {
    fn held_org_link(&self) -> ConversationFuture<'_, Option<HeldOrgLink>>;
    fn org_link_shares(
        &self,
        at_ms: u64,
        most: usize,
    ) -> ConversationFuture<'_, Option<OrgLinkShares>>;
    fn org_link(&self) -> ConversationFuture<'_, Option<OrgLink>> {
        Box::pin(async move { Ok(self.held_org_link().await?.map(|held| held.link)) })
    }
    fn link_org<'a>(
        &'a self,
        link: OrgLink,
        by: &'a PrincipalId,
        at_ms: u64,
    ) -> ConversationFuture<'a, ()>;
    fn unlink_org<'a>(&'a self, by: &'a PrincipalId, at_ms: u64) -> ConversationFuture<'a, usize>;
}
