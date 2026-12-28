use async_trait::async_trait;
use nessa_auth::application::org_publication::LeaveRequest;
use nessa_contract_people::methods::{
    EnterpriseGetInvite, EnterpriseGetInviteError, EnterpriseGetWaitingInvite,
    EnterpriseGetWaitingInviteError, EnterpriseJoin, EnterpriseJoinError, EnterpriseLeave,
    EnterpriseLeaveError, EnterpriseRenewLink, EnterpriseRenewLinkError,
};
use nessa_contract_people::shapes::{
    EnterpriseGetInviteResult, EnterpriseGetWaitingInviteResult, EnterpriseJoinResult,
    EnterpriseLeaveResult, EnterpriseRevisionResult, EnterpriseTokenParams,
};
use nessa_enterprise::domain::Refusal;
use nessa_enterprise::link::application::{
    Asked, InspectInviteError, JoinOutcome, Left, Passed, RepinOutcome,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::{NoParams, SharedRefusal};

use super::refusals::RefusedByEnterprise;
use super::EnterpriseArea;

#[async_trait]
impl Handle<EnterpriseGetInvite> for EnterpriseArea {
    async fn handle(
        &self,
        _: &Caller,
        params: EnterpriseTokenParams,
    ) -> Result<EnterpriseGetInviteResult, Refused<EnterpriseGetInviteError>> {
        let inspected = self.linked()?.inspect_invite(&params.token);
        let inspected = inspected.map_err(|error| {
            Refused::Because(match error {
                InspectInviteError::InvalidToken => EnterpriseGetInviteError::InviteTokenInvalid,
                InspectInviteError::Unavailable => {
                    return Refused::Shared(SharedRefusal::Unavailable)
                }
            })
        })?;
        Ok(EnterpriseGetInviteResult {
            enterprise: inspected.enterprise.as_str().to_owned(),
            enterprise_name: inspected.enterprise_name,
            organization_name: inspected.organization_name,
            expires_at_ms: inspected.expires_at_ms,
            authority_origin: inspected.authority_origin,
            fingerprint: inspected.fingerprint,
        })
    }
}

#[async_trait]
impl Handle<EnterpriseGetWaitingInvite> for EnterpriseArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<EnterpriseGetWaitingInviteResult, Refused<EnterpriseGetWaitingInviteError>> {
        let linked = self.linked()?;
        if !self.is_admin_here(caller).await? {
            return Err(Refused::Shared(SharedRefusal::NotAllowed));
        }
        let token = match &self.waiting {
            Some(waiting) => waiting.token().await,
            None => None,
        };
        let now = self.clock.unix_milliseconds();
        Ok(EnterpriseGetWaitingInviteResult {
            token: token.filter(|token| linked.waits(token, now)),
        })
    }
}

#[async_trait]
impl Handle<EnterpriseJoin> for EnterpriseArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: EnterpriseTokenParams,
    ) -> Result<EnterpriseJoinResult, Refused<EnterpriseJoinError>> {
        let joined = self.linked()?.join(&params.token, caller.principal());
        let outcome = joined.await;
        if let (
            Some(waiting),
            JoinOutcome::Joined { .. } | JoinOutcome::Refused(Refusal::InviteSpent),
        ) = (&self.waiting, &outcome)
        {
            waiting.used(&params.token).await;
        }
        match outcome {
            JoinOutcome::Joined {
                enterprise,
                revision,
            } => Ok(EnterpriseJoinResult {
                state: "joined".to_owned(),
                enterprise: enterprise.as_str().to_owned(),
                revision: revision.get(),
            }),
            JoinOutcome::InviteTokenInvalid => {
                Err(Refused::Because(EnterpriseJoinError::InviteTokenInvalid))
            }
            JoinOutcome::Refused(refusal) => {
                Err(Refused::Because(EnterpriseJoinError::because(refusal)))
            }
            JoinOutcome::Unavailable => Err(Refused::UnknownShared(SharedRefusal::Unavailable)),
        }
    }
}

#[async_trait]
impl Handle<EnterpriseRenewLink> for EnterpriseArea {
    async fn handle(
        &self,
        _: &Caller,
        params: EnterpriseTokenParams,
    ) -> Result<EnterpriseRevisionResult, Refused<EnterpriseRenewLinkError>> {
        match self.linked()?.repin(&params.token).await {
            RepinOutcome::Repinned { revision } => Ok(EnterpriseRevisionResult {
                revision: revision.get(),
            }),
            RepinOutcome::InviteTokenInvalid => Err(Refused::Because(
                EnterpriseRenewLinkError::InviteTokenInvalid,
            )),
            RepinOutcome::Unavailable => Err(Refused::UnknownShared(SharedRefusal::Unavailable)),
        }
    }
}

#[async_trait]
impl Handle<EnterpriseLeave> for EnterpriseArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<EnterpriseLeaveResult, Refused<EnterpriseLeaveError>> {
        let request = LeaveRequest {
            organization: caller.organization().clone(),
            initiator: caller.principal().clone(),
            at: self.clock.unix_seconds(),
        };
        match self.linked()?.leave(request).await {
            Asked::Left(Left::Leaving) => Ok(EnterpriseLeaveResult {
                state: "leaving".to_owned(),
            }),
            Asked::Left(left) => Err(not_left(left)),
            Asked::NotMember => Err(Refused::Shared(SharedRefusal::NotAllowed)),
            Asked::NotRecorded => Err(Refused::UnknownShared(SharedRefusal::Unavailable)),
        }
    }
}

pub(super) fn not_left(left: Left) -> Refused<EnterpriseLeaveError> {
    match left {
        Left::NotPublished(Passed::TooLarge) => {
            Refused::Because(EnterpriseLeaveError::EnterprisePublicationTooLarge)
        }
        Left::Refused(Refusal::EnterpriseOfOne) => {
            Refused::Because(EnterpriseLeaveError::EnterpriseOfOne)
        }
        Left::Refused(refusal) => Refused::Because(EnterpriseLeaveError::because(refusal)),
        Left::Leaving
        | Left::NotPublished(_)
        | Left::Busy
        | Left::Unreachable
        | Left::RegistryUnavailable => Refused::UnknownShared(SharedRefusal::Unavailable),
    }
}
