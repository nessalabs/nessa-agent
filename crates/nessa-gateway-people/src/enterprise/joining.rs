use async_trait::async_trait;
use nessa_auth::application::org_publication::LeaveRequest;
use nessa_enterprise::domain::Refusal;
use nessa_enterprise::link::application::{
    Asked, InspectInviteError, JoinOutcome, Left, Passed, RepinOutcome,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::{NoParams, SharedRefusal};
use nessa_protocol::product::generated::{
    EnterpriseInspectInviteResult, EnterpriseJoinResult, EnterpriseLeaveResult,
    EnterpriseRevisionResult, EnterpriseTokenParams,
};
use nessa_protocol::product::methods::{
    EnterpriseInspectInvite, EnterpriseInspectInviteError, EnterpriseJoin, EnterpriseJoinError,
    EnterpriseLeave, EnterpriseLeaveError, EnterpriseRepin, EnterpriseRepinError,
};

use super::refusals::RefusedByEnterprise;
use super::EnterpriseArea;

#[async_trait]
impl Handle<EnterpriseInspectInvite> for EnterpriseArea {
    async fn handle(
        &self,
        _: &Caller,
        params: EnterpriseTokenParams,
    ) -> Result<EnterpriseInspectInviteResult, Refused<EnterpriseInspectInviteError>> {
        let inspected = self.linked()?.inspect_invite(&params.token);
        let inspected = inspected.map_err(|error| {
            Refused::Because(match error {
                InspectInviteError::InvalidToken => {
                    EnterpriseInspectInviteError::InviteTokenInvalid
                }
                InspectInviteError::Unavailable => {
                    EnterpriseInspectInviteError::EnterpriseUnavailable
                }
            })
        })?;
        Ok(EnterpriseInspectInviteResult {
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
impl Handle<EnterpriseJoin> for EnterpriseArea {
    async fn handle(
        &self,
        _: &Caller,
        params: EnterpriseTokenParams,
    ) -> Result<EnterpriseJoinResult, Refused<EnterpriseJoinError>> {
        match self.linked()?.join(&params.token).await {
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
            JoinOutcome::Unavailable => {
                Err(Refused::Unknown(EnterpriseJoinError::EnterpriseUnavailable))
            }
        }
    }
}

#[async_trait]
impl Handle<EnterpriseRepin> for EnterpriseArea {
    async fn handle(
        &self,
        _: &Caller,
        params: EnterpriseTokenParams,
    ) -> Result<EnterpriseRevisionResult, Refused<EnterpriseRepinError>> {
        match self.linked()?.repin(&params.token).await {
            RepinOutcome::Repinned { revision } => Ok(EnterpriseRevisionResult {
                revision: revision.get(),
            }),
            RepinOutcome::InviteTokenInvalid => {
                Err(Refused::Because(EnterpriseRepinError::InviteTokenInvalid))
            }
            RepinOutcome::Unavailable => Err(Refused::Unknown(
                EnterpriseRepinError::EnterpriseUnavailable,
            )),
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
            Asked::NotRecorded => Err(Refused::Unknown(
                EnterpriseLeaveError::EnterpriseUnavailable,
            )),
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
        | Left::RegistryUnavailable => {
            Refused::Unknown(EnterpriseLeaveError::EnterpriseUnavailable)
        }
    }
}
