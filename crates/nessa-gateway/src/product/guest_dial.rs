use super::org_link::ServiceLinks;
use super::session_journal::SocketJournal;
use super::socket::{failure, success};
use super::state::ProductRouteState;
use crate::guest_bridge::application::DialRefusal;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::{org_statement::StatementRefusal, pairing::DeviceKey};
use nessa_protocol::product::generated::{
    EmptyResult, GuestDialErrorCode, GuestDialParams, GuestDialResult, GuestHangUpParams,
    GuestKeyResult, ProductMethod,
};
use nessa_protocol::product_contract::generated::SessionCloseReason;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};

pub fn bridge_path(gateway: &DeviceKey) -> String {
    format!("/guest/{}/session", gateway.hex())
}

pub(super) async fn bridge_admits(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    journal: &SocketJournal,
) -> Result<(), SessionCloseReason> {
    let admitted = bridge_admission(state, session).await;
    if admitted == Err(SessionCloseReason::AuthorizationLost) {
        journal.denied(session, ProductMethod::GuestDial.as_str());
    }
    admitted
}

async fn bridge_admission(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
) -> Result<(), SessionCloseReason> {
    let refused = |code: &str| {
        if code == "temporarily_unavailable" {
            SessionCloseReason::TemporaryUnavailable
        } else {
            SessionCloseReason::AuthorizationLost
        }
    };
    match super::read_access::paired_binding(state, session).await {
        Ok(None) => {}
        Ok(Some(_)) => return Err(SessionCloseReason::AuthorizationLost),
        Err(code) => return Err(refused(code)),
    }
    super::socket::admit_now(state, session, ProductMethod::GuestDial.as_str())
        .await
        .map(|_| ())
        .map_err(refused)
}

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    method: ProductMethod,
    frame: RequestFrame,
) -> OutgoingMessage {
    match super::read_access::paired_binding(state, session).await {
        Ok(None) => {}
        Ok(Some(_)) => return failure(&frame.id, "forbidden"),
        Err(code) => return failure(&frame.id, code),
    }
    let answer = match method {
        ProductMethod::GuestKey => key(state, &frame).await,
        ProductMethod::GuestDial => dial(state, &frame).await,
        ProductMethod::GuestHangUp => hang_up(state, session, &frame).await,
        _ => Err(GuestDialErrorCode::InvalidRequest),
    };
    answer.unwrap_or_else(|code| {
        tracing::info!(code = code.as_str(), "guest dial refused");
        failure(&frame.id, code.as_str())
    })
}

type Answer = Result<OutgoingMessage, GuestDialErrorCode>;

async fn key(state: &ProductRouteState, frame: &RequestFrame) -> Answer {
    let (bridges, service) = parts(state)?;
    let key = bridges
        .key(&ServiceLinks(service))
        .await
        .map_err(refusal_code)?;
    Ok(success(
        &frame.id,
        &GuestKeyResult {
            guest_key: key.hex(),
        },
    ))
}

async fn dial(state: &ProductRouteState, frame: &RequestFrame) -> Answer {
    let params: GuestDialParams = serde_json::from_value(frame.params.clone())
        .map_err(|_| GuestDialErrorCode::InvalidRequest)?;
    let gateway =
        DeviceKey::from_hex(&params.gateway_key).ok_or(GuestDialErrorCode::InvalidRequest)?;
    let (bridges, service) = parts(state)?;
    bridges
        .dial(&ServiceLinks(service), gateway, params.statement)
        .await
        .map_err(refusal_code)?;
    Ok(success(
        &frame.id,
        &GuestDialResult {
            path: bridge_path(&gateway),
        },
    ))
}

async fn hang_up(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: &RequestFrame,
) -> Answer {
    let params: GuestHangUpParams = serde_json::from_value(frame.params.clone())
        .map_err(|_| GuestDialErrorCode::InvalidRequest)?;
    let gateway =
        DeviceKey::from_hex(&params.gateway_key).ok_or(GuestDialErrorCode::InvalidRequest)?;
    let (bridges, service) = parts(state)?;
    bridges
        .hang_up(
            &ServiceLinks(service),
            &gateway,
            session.context().principal_id(),
        )
        .await
        .map_err(refusal_code)?;
    Ok(success(&frame.id, &EmptyResult {}))
}

fn parts(
    state: &ProductRouteState,
) -> Result<
    (
        &crate::guest_bridge::application::GuestBridges,
        &crate::conversation::application::ConversationService,
    ),
    GuestDialErrorCode,
> {
    let bridges = state
        .accounts
        .bridges
        .as_deref()
        .ok_or(GuestDialErrorCode::GuestUnavailable)?;
    let service = state
        .conversation
        .service
        .as_ref()
        .ok_or(GuestDialErrorCode::GuestUnavailable)?;
    Ok((bridges, service))
}

fn refusal_code(refusal: DialRefusal) -> GuestDialErrorCode {
    match refusal {
        DialRefusal::NotLinked => GuestDialErrorCode::OrgNotLinked,
        DialRefusal::Capacity => GuestDialErrorCode::GuestCapacity,
        DialRefusal::Unavailable => GuestDialErrorCode::GuestUnavailable,
        DialRefusal::Statement(refusal) => statement_code(refusal),
    }
}

fn statement_code(refusal: StatementRefusal) -> GuestDialErrorCode {
    match refusal {
        StatementRefusal::Malformed => GuestDialErrorCode::StatementMalformed,
        StatementRefusal::BadSignature => GuestDialErrorCode::StatementBadSignature,
        StatementRefusal::WrongKind => GuestDialErrorCode::StatementWrongKind,
        StatementRefusal::UnknownSigner => GuestDialErrorCode::StatementUnknownSigner,
        StatementRefusal::OtherOrganization => GuestDialErrorCode::StatementOtherOrganization,
        StatementRefusal::OtherGateway => GuestDialErrorCode::StatementOtherGateway,
        StatementRefusal::OtherKey => GuestDialErrorCode::StatementOtherKey,
        StatementRefusal::NotYetValid => GuestDialErrorCode::StatementNotYetValid,
        StatementRefusal::Expired => GuestDialErrorCode::StatementExpired,
        StatementRefusal::TooLong => GuestDialErrorCode::StatementTooLong,
        StatementRefusal::Older => GuestDialErrorCode::StatementExpired,
    }
}
