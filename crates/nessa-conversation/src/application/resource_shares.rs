use super::ConversationFuture;
use nessa_auth::application::resource_shares::{ShareRole, SharedKind};
use nessa_auth::domain::{OrganizationId, OwnerRef, PrincipalId};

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

    /// # Errors
    /// `Unavailable` when the store could not be read.
    fn issue_owner<'a>(
        &'a self,
        organization: &'a OrganizationId,
        issue: &'a str,
    ) -> ConversationFuture<'a, Option<nessa_auth::domain::Owner>>;
}
