use async_trait::async_trait;
use nessa_auth::application::resource_shares::SharedKind;
use nessa_auth::{domain::OrganizationId, domain::OwnerRef, domain::PrincipalId};
use nessa_conversation::application::{
    ConversationCaller, ConversationError, ConversationService, OrgQualifiedShareSubject,
    ReceivedCursor, ResourceShare, ShareAnswer, ShareAsk, SharedTarget, SharedWork,
};
use nessa_gateway_frame::Caller;

use super::{Eligible, NotShared, WorkShares};

impl From<ConversationError> for NotShared {
    fn from(error: ConversationError) -> Self {
        match error {
            ConversationError::InvalidInput => Self::Invalid,
            ConversationError::NotFound
            | ConversationError::Deleted
            | ConversationError::ChannelNotFound => Self::NotFound,
            ConversationError::ShareGrantChanged => Self::Changed,
            ConversationError::Capacity => Self::Full,
            _ => Self::Unavailable,
        }
    }
}

fn signed_in(caller: &Caller, action: &str) -> ConversationCaller {
    ConversationCaller::signed_in(caller.session(), action.to_owned())
}

#[async_trait]
impl WorkShares for ConversationService {
    async fn linked_organization(&self) -> Result<Option<OrganizationId>, NotShared> {
        let link = self.org_link().await?;
        Ok(link.map(|link| link.organization().clone()))
    }

    fn is_active(
        &self,
        organization: &OrganizationId,
        person: &PrincipalId,
    ) -> Result<bool, NotShared> {
        Ok(self.share_subject_active(organization, person)?)
    }

    async fn change(
        &self,
        caller: &Caller,
        request: String,
        ask: ShareAsk,
        now_ms: u64,
        eligible: Eligible<'_>,
    ) -> Result<ShareAnswer, NotShared> {
        let by = signed_in(caller, &request);
        let eligible = async { eligible.await.map_err(|_| ConversationError::Unavailable) };
        Ok(self.share_change(&by, ask, now_ms, eligible).await?)
    }

    async fn on(
        &self,
        caller: &Caller,
        kind: SharedKind,
        id: String,
    ) -> Result<Vec<ResourceShare>, NotShared> {
        let by = signed_in(caller, caller.frame());
        Ok(self.shares_on(&by, kind, id).await?)
    }

    async fn received(
        &self,
        caller: &Caller,
        person: &PrincipalId,
        after: Option<ReceivedCursor>,
    ) -> Result<Vec<ResourceShare>, NotShared> {
        let mut by = signed_in(caller, caller.frame());
        by.principal_id = person.clone();
        Ok(self.shares_received(&by, after).await?)
    }

    async fn work(&self, target: &SharedTarget) -> Result<Option<SharedWork>, NotShared> {
        Ok(self.shared_work(target).await?)
    }

    async fn any_live(
        &self,
        organization: &OrganizationId,
        subjects: &[OwnerRef],
        now_ms: u64,
    ) -> Result<bool, NotShared> {
        let live = self.has_live_share_for_subject(organization, subjects, now_ms);
        Ok(live.await?)
    }

    async fn subjects_elsewhere(
        &self,
        organization: &OrganizationId,
        now_ms: u64,
    ) -> Result<Vec<OrgQualifiedShareSubject>, NotShared> {
        let subjects = self.live_org_qualified_share_subjects(organization, now_ms);
        Ok(subjects.await?)
    }
}
