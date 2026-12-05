use super::socket::{failure, success};
use super::state::ProductRouteState;
use crate::conversation::application::{ConversationError, LinkOrgError};
use crate::guest_bridge::application::{HeldLink as BridgeLink, HeldLinks};
use nessa_auth::adapters::org_statement::open;
use nessa_auth::application::org_link::{
    may_hold, HeldLink, LinkOrg, LinkRefusal, OrgLink, OrgLinks,
};
use nessa_auth::application::org_offers::MAX_OFFERS_PER_SENDER;
use nessa_auth::application::ports::{AccessError, PortFuture};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::{
    org_statement::StatementRefusal, pairing::DeviceKey, OrganizationId, PrincipalId,
};
use nessa_protocol::product::generated::{
    OfferSubject, OrgGatewayProofParams, OrgGatewayProofResult, OrgLinkErrorCode, OrgLinkParams,
    OrgLinkStatusResult, OrgLinkView, OrgUnlinkResult,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use std::sync::Arc;

type Answer = Result<OutgoingMessage, OrgLinkErrorCode>;

pub(super) struct ServiceLinks<'a>(
    pub(super) &'a crate::conversation::application::ConversationService,
);

impl HeldLinks for ServiceLinks<'_> {
    fn held(&self) -> PortFuture<'_, Option<BridgeLink>, AccessError> {
        Box::pin(async move {
            self.0
                .held_org_link()
                .await
                .map(|held| {
                    held.map(|held| BridgeLink {
                        link: held.link,
                        linked_by: held.linked_by,
                    })
                })
                .map_err(|_| AccessError::Unavailable)
        })
    }
}

impl OrgLinks for ServiceLinks<'_> {
    fn current(&self) -> PortFuture<'_, Option<OrgLink>, AccessError> {
        Box::pin(async move {
            self.0
                .org_link()
                .await
                .map_err(|_| AccessError::Unavailable)
        })
    }
}

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    match super::read_access::paired_binding(state, session).await {
        Ok(None) => {}
        Ok(Some(_)) => return failure(&frame.id, "forbidden"),
        Err(code) => return failure(&frame.id, code),
    }
    let answer = match frame.method.as_str() {
        "org.link" => link(state, session, &frame).await,
        "org.unlink" => unlink(state, session, &frame).await,
        "org.linkStatus" => status(state, &frame).await,
        "org.gatewayProof" => gateway_proof(state, &frame).await,
        _ => Err(OrgLinkErrorCode::InvalidRequest),
    };
    answer.unwrap_or_else(|code| {
        tracing::info!(code = code.as_str(), "org link command refused");
        failure(&frame.id, code.as_str())
    })
}

async fn gateway_proof(state: &ProductRouteState, frame: &RequestFrame) -> Answer {
    let params: OrgGatewayProofParams = serde_json::from_value(frame.params.clone())
        .map_err(|_| OrgLinkErrorCode::InvalidRequest)?;
    let organization = OrganizationId::new(params.organization_id)
        .map_err(|_| OrgLinkErrorCode::InvalidRequest)?;
    let person = PrincipalId::new(params.person).map_err(|_| OrgLinkErrorCode::InvalidRequest)?;
    let guests = state
        .accounts
        .guests
        .as_ref()
        .ok_or(OrgLinkErrorCode::OrgLinkUnavailable)?;
    let service = state
        .conversation
        .service
        .as_ref()
        .ok_or(OrgLinkErrorCode::OrgLinkUnavailable)?;
    let held = held_link(service).await?;
    may_hold(
        held.as_ref().map(|(link, owner)| HeldLink { link, owner }),
        &organization,
        &person,
    )
    .map_err(link_refusal)?;
    let proved_at_ms = state.clock.unix_milliseconds();
    let proof = guests
        .prover
        .prove(&organization, &person, proved_at_ms)
        .ok_or(OrgLinkErrorCode::OrgLinkUnavailable)?;
    Ok(success(
        &frame.id,
        &OrgGatewayProofResult {
            gateway_key: guests.this_gateway.hex(),
            proof: proof.iter().map(|byte| format!("{byte:02x}")).collect(),
            proved_at_ms,
        },
    ))
}

fn view(link: &OrgLink) -> OrgLinkView {
    OrgLinkView {
        organization_id: link.organization().as_str().to_owned(),
        organization_name: link.organization_name().to_owned(),
        keys: link.keys().iter().map(DeviceKey::hex).collect(),
        registered_until_ms: link.registered_until_ms(),
        renew_from_ms: link.renew_from_ms(),
        relay: link.relay().map(str::to_owned),
    }
}

fn unavailable(_: ConversationError) -> OrgLinkErrorCode {
    OrgLinkErrorCode::OrgLinkUnavailable
}

fn statement_code(refusal: StatementRefusal) -> OrgLinkErrorCode {
    match refusal {
        StatementRefusal::Malformed => OrgLinkErrorCode::StatementMalformed,
        StatementRefusal::BadSignature => OrgLinkErrorCode::StatementBadSignature,
        StatementRefusal::WrongKind => OrgLinkErrorCode::StatementWrongKind,
        StatementRefusal::UnknownSigner => OrgLinkErrorCode::StatementUnknownSigner,
        StatementRefusal::OtherOrganization => OrgLinkErrorCode::StatementOtherOrganization,
        StatementRefusal::OtherGateway => OrgLinkErrorCode::StatementOtherGateway,
        StatementRefusal::OtherKey => OrgLinkErrorCode::StatementOtherKey,
        StatementRefusal::NotYetValid => OrgLinkErrorCode::StatementNotYetValid,
        StatementRefusal::Expired => OrgLinkErrorCode::StatementExpired,
        StatementRefusal::TooLong => OrgLinkErrorCode::StatementTooLong,
        StatementRefusal::Older => OrgLinkErrorCode::StatementOlder,
    }
}

fn link_refusal(refusal: LinkRefusal) -> OrgLinkErrorCode {
    match refusal {
        LinkRefusal::Malformed => OrgLinkErrorCode::InvalidRequest,
        LinkRefusal::OtherOrganization => OrgLinkErrorCode::OrgMismatch,
        LinkRefusal::OtherPerson => OrgLinkErrorCode::PersonMismatch,
        LinkRefusal::Changed => OrgLinkErrorCode::OrgLinkChanged,
        LinkRefusal::Statement(refusal) => statement_code(refusal),
    }
}

async fn held_link(
    service: &crate::conversation::application::ConversationService,
) -> Result<Option<(OrgLink, PrincipalId)>, OrgLinkErrorCode> {
    service
        .org_link()
        .await
        .map_err(unavailable)?
        .as_ref()
        .map(held_owner)
        .transpose()
}

fn held_owner(link: &OrgLink) -> Result<(OrgLink, PrincipalId), OrgLinkErrorCode> {
    let owner = open(link.registration())
        .ok()
        .and_then(|registration| registration.registered_owner().cloned())
        .ok_or(OrgLinkErrorCode::OrgLinkUnavailable)?;
    Ok((link.clone(), owner))
}

async fn link(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: &RequestFrame,
) -> Answer {
    let params: OrgLinkParams = serde_json::from_value(frame.params.clone())
        .map_err(|_| OrgLinkErrorCode::InvalidRequest)?;
    let guests = state
        .accounts
        .guests
        .as_ref()
        .ok_or(OrgLinkErrorCode::OrgLinkUnavailable)?;
    let service = state
        .conversation
        .service
        .as_ref()
        .ok_or(OrgLinkErrorCode::OrgLinkUnavailable)?;
    let organization = OrganizationId::new(params.organization_id)
        .map_err(|_| OrgLinkErrorCode::InvalidRequest)?;
    let keys = params
        .keys
        .iter()
        .map(|key| DeviceKey::from_hex(key))
        .collect::<Option<Vec<_>>>()
        .ok_or(OrgLinkErrorCode::InvalidRequest)?;
    let registration = open(&params.registration).map_err(statement_code)?;
    let now = state.clock.unix_milliseconds();
    let link = service
        .link_org(
            |held| {
                let held = held.map(held_owner).transpose()?;
                LinkOrg {
                    this_gateway: &guests.this_gateway,
                    now_ms: now,
                    renews: params.renews,
                }
                .execute(
                    organization,
                    params.organization_name,
                    keys,
                    &registration,
                    params.relay,
                    held.as_ref().map(|(link, owner)| HeldLink { link, owner }),
                )
                .map_err(link_refusal)
            },
            session.context().principal_id(),
            now,
        )
        .await
        .map_err(|error| match error {
            LinkOrgError::Refused(code) => code,
            LinkOrgError::Store(ConversationError::IdempotencyConflict) => {
                OrgLinkErrorCode::OrgMismatch
            }
            LinkOrgError::Store(ConversationError::OrgLinkStale) => {
                OrgLinkErrorCode::StatementOlder
            }
            LinkOrgError::Store(other) => unavailable(other),
        })?;
    if let Some(bridges) = state.accounts.bridges.as_ref() {
        bridges.follow_link(&ServiceLinks(service)).await;
    }
    Ok(success(
        &frame.id,
        &OrgLinkStatusResult {
            link: Some(view(&link)),
            gateway_key: None,
            shared_with: None,
            shared_with_complete: None,
        },
    ))
}

async fn unlink(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: &RequestFrame,
) -> Answer {
    let service = state
        .conversation
        .service
        .as_ref()
        .ok_or(OrgLinkErrorCode::OrgLinkUnavailable)?;
    let principal = session.context().principal_id().clone();
    let at_ms = state.clock.unix_milliseconds();
    let removed = match state.accounts.guests.clone() {
        Some(guests) => {
            let service = service.clone();
            let roster = Arc::clone(&guests.roster);
            roster
                .transact(move |transition| async move {
                    let removed = service.unlink_org(&principal, at_ms).await?;
                    guests.roster.release_all(&transition, &principal);
                    Ok(removed)
                })
                .await
        }
        None => service.unlink_org(&principal, at_ms).await,
    }
    .map_err(unavailable)?;
    if let Some(bridges) = state.accounts.bridges.as_ref() {
        bridges.follow_link(&ServiceLinks(service)).await;
    }
    Ok(success(
        &frame.id,
        &OrgUnlinkResult {
            removed_shares: u64::try_from(removed).unwrap_or(u64::MAX),
        },
    ))
}

async fn status(state: &ProductRouteState, frame: &RequestFrame) -> Answer {
    let service = state
        .conversation
        .service
        .as_ref()
        .ok_or(OrgLinkErrorCode::OrgLinkUnavailable)?;
    let this_gateway = state
        .accounts
        .guests
        .as_ref()
        .map(|guests| guests.this_gateway.hex());
    let held = service
        .org_link_shares(state.clock.unix_milliseconds(), MAX_OFFERS_PER_SENDER)
        .await
        .map_err(unavailable)?;
    Ok(success(
        &frame.id,
        &OrgLinkStatusResult {
            gateway_key: this_gateway,
            link: held.as_ref().map(|held| view(&held.link)),
            shared_with_complete: held.as_ref().map(|held| held.complete),
            shared_with: held.map(|held| {
                held.shared_with
                    .iter()
                    .map(|subject| OfferSubject {
                        kind: subject.kind().to_owned(),
                        id: subject.id().to_owned(),
                    })
                    .collect()
            }),
        },
    ))
}
