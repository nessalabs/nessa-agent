use super::socket::{failure, success};
use super::state::ProductRouteState;
use crate::org_attest::application::{OrgAttest, OrgRefusal};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::pairing::DeviceKey;
use nessa_protocol::product::generated::{
    OrgAttestGatewayParams, OrgAttestSessionParams, OrgErrorCode, OrgKeysResult,
    OrgStatementResult, ProductMethod,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use std::sync::Arc;

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    method: ProductMethod,
    frame: RequestFrame,
) -> OutgoingMessage {
    let answer = match admitted(state, session).await {
        Ok(org) => match method {
            ProductMethod::OrgKeys => Ok(keys(&org, session, &frame)),
            ProductMethod::OrgAttestGateway => attest_gateway(state, &org, session, &frame).await,
            ProductMethod::OrgAttestSession => attest_session(state, &org, session, &frame).await,
            _ => Err(OrgErrorCode::InvalidRequest),
        },
        Err(code) => Err(code),
    };
    answer.unwrap_or_else(|code| {
        tracing::info!(code = code.as_str(), "org command refused");
        failure(&frame.id, code.as_str())
    })
}

pub(super) async fn admitted(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
) -> Result<Arc<OrgAttest>, OrgErrorCode> {
    match super::socket::admit_grant(state, session, "owner.surface").await {
        Ok(()) => {}
        Err("forbidden") => return Err(OrgErrorCode::NotAMember),
        Err(_) => return Err(OrgErrorCode::OrgUnavailable),
    }
    state
        .accounts
        .org
        .clone()
        .ok_or(OrgErrorCode::OrgUnavailable)
}

pub(super) fn code(refusal: OrgRefusal) -> OrgErrorCode {
    match refusal {
        OrgRefusal::Invalid => OrgErrorCode::InvalidRequest,
        OrgRefusal::NotAMember => OrgErrorCode::NotAMember,
        OrgRefusal::ProofInvalid => OrgErrorCode::GatewayProofInvalid,
        OrgRefusal::NoOffer => OrgErrorCode::NoOffer,
        OrgRefusal::NotRegistered => OrgErrorCode::NotRegistered,
        OrgRefusal::SubjectNotFound => OrgErrorCode::SubjectNotFound,
        OrgRefusal::OfferNotFound => OrgErrorCode::OfferNotFound,
        OrgRefusal::Capacity => OrgErrorCode::OfferCapacity,
        OrgRefusal::Unavailable => OrgErrorCode::OrgUnavailable,
    }
}

pub(super) fn key(hex: &str) -> Result<DeviceKey, OrgErrorCode> {
    DeviceKey::from_hex(hex).ok_or(OrgErrorCode::InvalidRequest)
}

fn signature(hex: &str) -> Result<[u8; 64], OrgErrorCode> {
    let bytes = (hex.len() == 128 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then(|| {
            (0..64)
                .map(|at| u8::from_str_radix(&hex[at * 2..at * 2 + 2], 16).ok())
                .collect::<Option<Vec<u8>>>()
        })
        .flatten()
        .ok_or(OrgErrorCode::InvalidRequest)?;
    bytes.try_into().map_err(|_| OrgErrorCode::InvalidRequest)
}

fn keys(org: &OrgAttest, session: &AuthenticatedSession, frame: &RequestFrame) -> OutgoingMessage {
    let keys = org.keys(session.context().organization_id());
    success(
        &frame.id,
        &OrgKeysResult {
            organization_id: keys.organization.as_str().to_owned(),
            organization_name: keys.name,
            keys: keys.keys.iter().map(DeviceKey::hex).collect(),
            relay: keys.relay,
        },
    )
}

async fn attest_gateway(
    state: &ProductRouteState,
    org: &OrgAttest,
    session: &AuthenticatedSession,
    frame: &RequestFrame,
) -> Result<OutgoingMessage, OrgErrorCode> {
    let params: OrgAttestGatewayParams =
        serde_json::from_value(frame.params.clone()).map_err(|_| OrgErrorCode::InvalidRequest)?;
    let context = session.context();
    let sealed = org
        .attest_gateway(
            context.organization_id(),
            context.principal_id(),
            key(&params.gateway_key)?,
            params.proved_at_ms,
            &signature(&params.proof)?,
        )
        .await
        .map_err(code)?;
    Ok(success(
        &frame.id,
        &OrgStatementResult {
            statement: sealed.statement,
            until_ms: sealed.until_ms,
            server_now_ms: state.clock.unix_milliseconds(),
        },
    ))
}

async fn attest_session(
    state: &ProductRouteState,
    org: &OrgAttest,
    session: &AuthenticatedSession,
    frame: &RequestFrame,
) -> Result<OutgoingMessage, OrgErrorCode> {
    let params: OrgAttestSessionParams =
        serde_json::from_value(frame.params.clone()).map_err(|_| OrgErrorCode::InvalidRequest)?;
    let context = session.context();
    let sealed = org
        .attest_session(
            context.organization_id(),
            context.principal_id(),
            key(&params.gateway_key)?,
            key(&params.guest_key)?,
        )
        .await
        .map_err(code)?;
    Ok(success(
        &frame.id,
        &OrgStatementResult {
            statement: sealed.statement,
            until_ms: sealed.until_ms,
            server_now_ms: state.clock.unix_milliseconds(),
        },
    ))
}
