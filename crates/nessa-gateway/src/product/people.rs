use super::socket::{failure, failure_with_details, success};
use super::state::{HostedPeopleRoutes, ProductRouteState};
use nessa_auth::application::hosted_people::{
    HostedAct, HostedPeopleError, InviteId, InviteRequest, InvitedBy, WaitingInvite,
};
use nessa_auth::application::identity_verifier::{ExternalRole, MembershipSource};
use nessa_auth::application::people_admin::{PersonAdminError, PersonRenameRequest};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::{NormalizedEmail, PersonName, PrincipalId};
use nessa_protocol::product::generated::{
    MembershipRole, MembershipSource as WireSource, PersonChangeResult, PersonInvite,
    PersonInviteParams, PersonInviteResult, PersonInvitesParams, PersonInvitesResult,
    PersonMembershipResult, PersonRemoveParams, PersonRenameParams, PersonRenameResult,
    PersonRestoreParams, PersonSetRoleParams, PersonWithdrawInviteParams, ProductMethod,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use serde_json::json;

const MANAGED_BY_PROVIDER: &str = "membership_managed_by_provider";
const PERSON_NOT_FOUND: &str = "person_not_found";
const INVITE_NOT_FOUND: &str = "invite_not_found";
const INVITES_PAGE: usize = 32;

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    method: ProductMethod,
    frame: RequestFrame,
) -> OutgoingMessage {
    match method {
        ProductMethod::PersonRename => rename(state, session, frame).await,
        ProductMethod::PersonMembership => {
            let hosted = state.accounts.hosted_people.as_ref();
            success(
                &frame.id,
                &PersonMembershipResult {
                    source: hosted.map(|hosted| wire_source(hosted.source)),
                    managed: hosted.is_some_and(|hosted| hosted.people.manages(hosted.source)),
                },
            )
        }
        managing_method => {
            let Some(hosted) = state.accounts.hosted_people.as_ref() else {
                return failure(&frame.id, MANAGED_BY_PROVIDER);
            };
            let act = HostedAct {
                by: session.context().principal_id().clone(),
                epoch: hosted.epoch,
                at: state.clock.unix_seconds(),
                source: hosted.source,
            };
            manage(hosted, &act, managing_method, frame).await
        }
    }
}

fn wire_source(source: MembershipSource) -> WireSource {
    match source {
        MembershipSource::Feed => WireSource::Feed,
        MembershipSource::Listing => WireSource::Listing,
        MembershipSource::Roster => WireSource::Roster,
        MembershipSource::Token => WireSource::Token,
    }
}

fn external_role(role: MembershipRole) -> ExternalRole {
    match role {
        MembershipRole::Admin => ExternalRole::Admin,
        MembershipRole::Member => ExternalRole::Member,
    }
}

fn wire_role(role: ExternalRole) -> MembershipRole {
    match role {
        ExternalRole::Admin => MembershipRole::Admin,
        ExternalRole::Member => MembershipRole::Member,
    }
}

fn wire_invite(invite: WaitingInvite) -> PersonInvite {
    PersonInvite {
        invite_id: invite.id.as_str().to_owned(),
        email: invite.email.as_str().to_owned(),
        role: wire_role(invite.role),
        display_name: invite.display_name.map(|name| name.as_str().to_owned()),
        invited_by: match invite.invited_by {
            InvitedBy::Principal(principal) => Some(principal.as_str().to_owned()),
            InvitedBy::Deployment | InvitedBy::Provider => None,
        },
        invited_at: invite.at,
        expires_at: invite.expires_at,
    }
}

fn invites_page(mut waiting: Vec<WaitingInvite>, after: Option<&InviteId>) -> PersonInvitesResult {
    waiting.retain(|invite| after.is_none_or(|after| &invite.id > after));
    waiting.sort_by(|left, right| left.id.cmp(&right.id));
    let more = waiting.len() > INVITES_PAGE;
    waiting.truncate(INVITES_PAGE);
    PersonInvitesResult {
        next: waiting
            .last()
            .filter(|_| more)
            .map(|last| last.id.as_str().to_owned()),
        invites: waiting.into_iter().map(wire_invite).collect(),
    }
}

fn refused(request_id: &str, error: HostedPeopleError, missing: &str) -> OutgoingMessage {
    failure(
        request_id,
        match error {
            HostedPeopleError::ManagedByProvider => MANAGED_BY_PROVIDER,
            HostedPeopleError::Invalid => "invalid_request",
            HostedPeopleError::NotFound => missing,
            HostedPeopleError::Conflict => "person_standing_conflict",
            HostedPeopleError::LastAdmin => "person_last_admin",
            HostedPeopleError::Capacity => "person_capacity",
            HostedPeopleError::Deposed | HostedPeopleError::Unavailable => {
                "person_store_unavailable"
            }
        },
    )
}

fn changed(
    request_id: &str,
    outcome: Result<(), HostedPeopleError>,
    missing: &str,
) -> OutgoingMessage {
    match outcome {
        Ok(()) => success(request_id, &PersonChangeResult {}),
        Err(error) => refused(request_id, error, missing),
    }
}

fn invite_request(params: PersonInviteParams) -> Option<InviteRequest> {
    Some(InviteRequest {
        email: NormalizedEmail::parse(&params.email).ok()?,
        role: external_role(params.role),
        display_name: match params.display_name {
            Some(name) => Some(PersonName::new(name).ok()?),
            None => None,
        },
    })
}

fn params<T: serde::de::DeserializeOwned>(frame: RequestFrame) -> Option<T> {
    serde_json::from_value(frame.params).ok()
}

async fn manage(
    hosted: &HostedPeopleRoutes,
    act: &HostedAct,
    method: ProductMethod,
    frame: RequestFrame,
) -> OutgoingMessage {
    let id = frame.id.clone();
    let people = hosted.people.as_ref();
    let invalid = || failure(&id, "invalid_request");
    match method {
        ProductMethod::PersonInvite => {
            let Some(request) = params(frame).and_then(invite_request) else {
                return invalid();
            };
            match people.invite(request, act).await {
                Ok(invite) => success(
                    &id,
                    &PersonInviteResult {
                        invite_id: invite.as_str().to_owned(),
                    },
                ),
                Err(error) => refused(&id, error, INVITE_NOT_FOUND),
            }
        }
        ProductMethod::PersonInvites => {
            let Some(after) =
                params::<PersonInvitesParams>(frame).and_then(|params| match params.after {
                    Some(after) => InviteId::parse(&after).map(Some),
                    None => Some(None),
                })
            else {
                return invalid();
            };
            match people.list_invites(act).await {
                Ok(invites) => success(&id, &invites_page(invites, after.as_ref())),
                Err(error) => refused(&id, error, INVITE_NOT_FOUND),
            }
        }
        ProductMethod::PersonWithdrawInvite => {
            let Some(invite) = params::<PersonWithdrawInviteParams>(frame)
                .and_then(|params| InviteId::parse(&params.invite_id))
            else {
                return invalid();
            };
            changed(&id, people.withdraw(&invite, act).await, INVITE_NOT_FOUND)
        }
        ProductMethod::PersonRemove => {
            let Some(person) = params::<PersonRemoveParams>(frame)
                .and_then(|params| PrincipalId::new(params.principal_id).ok())
            else {
                return invalid();
            };
            changed(&id, people.remove(&person, act).await, PERSON_NOT_FOUND)
        }
        ProductMethod::PersonRestore => {
            let Some((person, role)) = params::<PersonRestoreParams>(frame).and_then(|params| {
                Some((PrincipalId::new(params.principal_id).ok()?, params.role))
            }) else {
                return invalid();
            };
            changed(
                &id,
                people.restore(&person, external_role(role), act).await,
                PERSON_NOT_FOUND,
            )
        }
        ProductMethod::PersonSetRole => {
            let Some((person, role)) = params::<PersonSetRoleParams>(frame).and_then(|params| {
                Some((PrincipalId::new(params.principal_id).ok()?, params.role))
            }) else {
                return invalid();
            };
            changed(
                &id,
                people.set_role(&person, external_role(role), act).await,
                PERSON_NOT_FOUND,
            )
        }
        _ => failure(&id, "unknown_method"),
    }
}

async fn rename(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Some(people) = state.accounts.people.as_ref() else {
        return failure(&frame.id, "person_store_unavailable");
    };
    let Some((revision, person, name)) = serde_json::from_value::<PersonRenameParams>(frame.params)
        .ok()
        .and_then(|params| {
            Some((
                params.revision,
                PrincipalId::new(params.principal_id).ok()?,
                PersonName::new(params.display_name).ok()?,
            ))
        })
    else {
        return failure(&frame.id, "invalid_request");
    };
    let request = PersonRenameRequest {
        organization: session.context().organization_id().clone(),
        initiator: session.context().principal_id().clone(),
        base_revision: revision,
        person,
        name,
        at: state.clock.unix_seconds(),
    };
    match people.rename(request).await {
        Ok(revision) => success(&frame.id, &PersonRenameResult { revision }),
        Err(PersonAdminError::RevisionConflict { revision }) => failure_with_details(
            &frame.id,
            "revision_conflict",
            json!({ "revision": revision }),
        ),
        Err(PersonAdminError::NotFound) => failure(&frame.id, "person_not_found"),
        Err(PersonAdminError::Capacity) => failure(&frame.id, "person_capacity"),
        Err(PersonAdminError::Unavailable) => failure(&frame.id, "person_store_unavailable"),
    }
}

#[cfg(test)]
#[path = "../../tests/product/people.rs"]
mod tests;
