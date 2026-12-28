use super::org_link::ServiceLinks;
use super::refusals::nothing_done;
use super::session_journal::SocketJournal;
use super::socket::{
    close_reason, close_session, current_identity, expired, sign_in, BearerProof, SignedIn,
    SignedInSession,
};
use super::state::ProductRouteState;
use crate::guest_bridge::application::{
    BridgeEnd, DialFailure, DialRefusal, GuestBridges, GuestLink,
};
use crate::product::method_list::ProductMethod;
use axum::extract::ws::Message;
use axum::Error;
use futures_util::{Sink, SinkExt, Stream, StreamExt};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_contract_people::shapes::GuestsRefreshParams;
use nessa_product_values::shapes::ConnectionCloseReason;
use nessa_product_values::{
    limits::{PRODUCT_HANDSHAKE_METHOD, PRODUCT_VERSION},
    shapes::ConnectionAuthenticateParams,
    SharedRefusal,
};
use nessa_protocol::product::handshake::accepted_termination;
use nessa_protocol::product_contract::bridged_close;
use nessa_protocol::protocol::RequestFrame;
use nessa_timer::clock::{interval, timeout};
use serde_json::Value;
use std::sync::Arc;
use tokio::sync::watch;
use tokio::time::MissedTickBehavior;

pub const BRIDGE_REQUEST_PREFIX: &str = "nessa-l:";

struct OpenBridge {
    bridges: Arc<GuestBridges>,
    gateway: DeviceKey,
    id: u64,
}

impl Drop for OpenBridge {
    fn drop(&mut self) {
        self.bridges.bridge_closed(&self.gateway, self.id);
    }
}

pub fn bridge_path(gateway: &DeviceKey) -> String {
    format!("/guest/{}/connection", gateway.hex())
}

pub(super) async fn bridge_admits(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    journal: &SocketJournal,
) -> Result<(), ConnectionCloseReason> {
    let admitted = bridge_admission(state, session).await;
    if admitted == Err(ConnectionCloseReason::AuthorizationLost) {
        journal.denied(session, ProductMethod::GuestsDial.as_str(), None);
    }
    admitted
}

async fn bridge_admission(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
) -> Result<(), ConnectionCloseReason> {
    let refused = |code: &str| {
        if SharedRefusal::passes(code) {
            ConnectionCloseReason::TemporaryUnavailable
        } else {
            ConnectionCloseReason::AuthorizationLost
        }
    };
    super::socket::admit_grant(state, session, "owner.surface")
        .await
        .map_err(refused)?;
    super::socket::admit_now(state, session, ProductMethod::GuestsDial.as_str())
        .await
        .map(|_| ())
        .map_err(refused)
}

pub async fn serve_bridge<S>(mut socket: S, state: ProductRouteState, gateway: DeviceKey)
where
    S: Stream<Item = Result<Message, Error>> + Sink<Message> + Unpin + Send + 'static,
{
    let reason = bridge(&mut socket, &state, gateway).await;
    if let Some(reason) = reason {
        close_session(state.settings.write_timeout(), &mut socket, reason).await;
    }
}

async fn bridge<S>(
    socket: &mut S,
    state: &ProductRouteState,
    gateway: DeviceKey,
) -> Option<ConnectionCloseReason>
where
    S: Stream<Item = Result<Message, Error>> + Sink<Message> + Unpin + Send + 'static,
{
    let signed = sign_in(socket, state, &BearerProof).await?;
    let SignedIn::Session(signed) = signed else {
        return Some(ConnectionCloseReason::GuestEnded);
    };
    let SignedInSession {
        request_id,
        session,
        journal,
        handshake,
        ..
    } = *signed;
    journal.bridging(gateway);
    match bridge_admits(state, &session, &journal).await {
        Ok(()) => {}
        Err(ConnectionCloseReason::TemporaryUnavailable) => {
            return Some(ConnectionCloseReason::GuestRetry)
        }
        Err(_) => return Some(ConnectionCloseReason::GuestEnded),
    }
    let (Some(bridges), Some(service)) = (
        state.accounts.bridges.clone(),
        state.conversation.service.as_ref(),
    ) else {
        return Some(ConnectionCloseReason::GuestRetry);
    };
    let lease = match bridges
        .open_bridge(
            &ServiceLinks(service),
            session.context().principal_id(),
            &gateway,
        )
        .await
    {
        Ok(lease) => lease,
        Err(DialRefusal::NotTheLinker) => {
            journal.denied(&session, ProductMethod::GuestsDial.as_str(), None);
            return Some(ConnectionCloseReason::GuestEnded);
        }
        Err(_) => return Some(ConnectionCloseReason::GuestRetry),
    };
    let lease_id = lease.id;
    let _open = OpenBridge {
        bridges: bridges.clone(),
        gateway,
        id: lease.id,
    };
    let mut ended = lease.ended;
    journal.ends_with(ended.clone());
    let mut refreshes = lease.refreshes;
    let statement = lease.route.statement.clone();
    let handshake_timeout = state.settings.handshake_timeout();
    let dialer = bridges.dialer();
    let setup = async {
        let mut link = match dialer.dial(lease.route).await {
            Ok(link) => link,
            Err(DialFailure::Away) => return Err(ConnectionCloseReason::GuestAway),
            Err(DialFailure::Unreachable) => return Err(ConnectionCloseReason::GuestRetry),
        };
        let ready = timeout(
            handshake_timeout,
            authenticate_on(
                state,
                &mut link,
                &request_id,
                statement,
                handshake.client,
                handshake.surface,
            ),
        )
        .await
        .unwrap_or(Err(ConnectionCloseReason::GuestRetry))?;
        Ok((link, ready))
    };
    let (mut link, ready) = match unless_ended(&mut ended.clone(), setup).await {
        Ok(set_up) => set_up,
        Err(reason) => return Some(reason),
    };
    if to_window(state, socket, ready).await.is_err() {
        return None;
    }
    let mut recheck = interval(state.settings.current_state_interval());
    recheck.set_missed_tick_behavior(MissedTickBehavior::Delay);
    recheck.tick().await;
    let expiry = expired(state, &session);
    tokio::pin!(expiry);
    let mut refresh_sequence = 0_u64;
    loop {
        tokio::select! {
            incoming = socket.next() => match incoming {
                Some(Ok(Message::Text(text))) => {
                    match refused_from_window(text.as_str()) {
                        None => {
                            if to_personal_gateway(state, &mut link, text.as_str().as_bytes().to_vec()).await.is_err() {
                                return Some(ConnectionCloseReason::GuestRetry);
                            }
                        }
                        Some(refusal) => {
                            let Ok(text) = refusal.to_wire_text() else {
                                return Some(ConnectionCloseReason::GuestRetry);
                            };
                            if to_window(state, socket, text).await.is_err() {
                                return None;
                            }
                        }
                    }
                }
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => {
                    let _ = link.close().await;
                    return None;
                }
                Some(Ok(_)) => {}
            },
            frame = link.next() => match frame {
                Some(Ok(bytes)) => {
                    let Ok(text) = String::from_utf8(bytes) else {
                        return Some(ConnectionCloseReason::GuestRetry);
                    };
                    match from_personal_gateway(&text) {
                        Passage::Forward => {
                            if to_window(state, socket, text).await.is_err() {
                                return None;
                            }
                        }
                        Passage::Kept => {}
                        Passage::RefreshRefused => bridges.refresh_refused(&gateway, lease_id),
                        Passage::Close(reason) => return Some(reason),
                    }
                }
                Some(Err(_)) | None => return Some(ConnectionCloseReason::GuestRetry),
            },
            reason = lease_end(&mut ended) => {
                let _ = link.close().await;
                return Some(reason);
            },
            refreshed = refreshes.recv() => {
                let Some(statement) = refreshed else {
                    return Some(ConnectionCloseReason::GuestEnded);
                };
                refresh_sequence += 1;
                let id = format!("{BRIDGE_REQUEST_PREFIX}{refresh_sequence}");
                let Some(bytes) = RequestFrame::new(&id, "guests.refresh", &GuestsRefreshParams { statement })
                    .ok()
                    .and_then(|frame| serde_json::to_vec(&frame).ok())
                else {
                    return Some(ConnectionCloseReason::GuestRetry);
                };
                if to_personal_gateway(state, &mut link, bytes).await.is_err() {
                    return Some(ConnectionCloseReason::GuestRetry);
                }
            },
            _ = state.closed() => {
                let _ = link.close().await;
                return Some(ConnectionCloseReason::TemporaryUnavailable);
            },
            _ = &mut expiry => {
                let _ = link.close().await;
                return Some(ConnectionCloseReason::CredentialExpired);
            },
            _ = recheck.tick() => {
                bridges.follow_link(&ServiceLinks(service)).await;
                let checked = match current_identity(state, &session).await {
                    Ok((current, _)) => bridge_admits(state, &current, &journal).await,
                    Err(error) => Err(close_reason(error)),
                };
                if let Err(reason) = checked {
                    let _ = link.close().await;
                    return Some(reason);
                }
            },
        }
    }
}

async fn authenticate_on(
    state: &ProductRouteState,
    link: &mut GuestLink,
    request_id: &str,
    statement: String,
    client: Value,
    surface: Value,
) -> Result<String, ConnectionCloseReason> {
    let challenge = next_text(link).await?;
    let challenge: Value =
        serde_json::from_str(&challenge).map_err(|_| ConnectionCloseReason::GuestRetry)?;
    let nonce = (challenge["type"] == "event" && challenge["event"] == "connection.challenged")
        .then(|| challenge["payload"]["nonce"].as_str())
        .flatten()
        .ok_or(ConnectionCloseReason::GuestRetry)?
        .to_owned();
    let params = ConnectionAuthenticateParams {
        min_version: PRODUCT_VERSION,
        max_version: PRODUCT_VERSION,
        nonce,
        credential: statement,
        client: serde_json::from_value(client).map_err(|_| ConnectionCloseReason::GuestRetry)?,
        surface: serde_json::from_value(surface).map_err(|_| ConnectionCloseReason::GuestRetry)?,
    };
    let bytes = RequestFrame::new(request_id, PRODUCT_HANDSHAKE_METHOD, &params)
        .ok()
        .and_then(|frame| serde_json::to_vec(&frame).ok())
        .ok_or(ConnectionCloseReason::GuestRetry)?;
    to_personal_gateway(state, link, bytes)
        .await
        .map_err(|()| ConnectionCloseReason::GuestRetry)?;
    loop {
        let answer = next_text(link).await?;
        let parsed: Value =
            serde_json::from_str(&answer).map_err(|_| ConnectionCloseReason::GuestRetry)?;
        if parsed["type"] == "res" && parsed["id"] == request_id {
            if parsed["ok"] == true {
                return Ok(answer);
            }
            continue;
        }
        match from_personal_gateway(&answer) {
            Passage::Close(reason) => return Err(reason),
            Passage::RefreshRefused => return Err(ConnectionCloseReason::GuestRetry),
            Passage::Forward | Passage::Kept => {}
        }
    }
}

async fn unless_ended<T>(
    ended: &mut watch::Receiver<Option<BridgeEnd>>,
    work: impl std::future::Future<Output = Result<T, ConnectionCloseReason>>,
) -> Result<T, ConnectionCloseReason> {
    tokio::select! {
        biased;
        reason = lease_end(ended) => Err(reason),
        done = work => done,
    }
}

async fn lease_end(ended: &mut watch::Receiver<Option<BridgeEnd>>) -> ConnectionCloseReason {
    match ended.wait_for(Option::is_some).await.map(|end| end.clone()) {
        Ok(Some(BridgeEnd::RefreshRefused)) => ConnectionCloseReason::GuestRetry,
        Ok(Some(BridgeEnd::Replaced | BridgeEnd::HungUp { .. } | BridgeEnd::Unlinked) | None)
        | Err(_) => ConnectionCloseReason::GuestEnded,
    }
}

async fn to_personal_gateway(
    state: &ProductRouteState,
    link: &mut GuestLink,
    bytes: Vec<u8>,
) -> Result<(), ()> {
    match timeout(state.settings.write_timeout(), link.send(bytes)).await {
        Ok(Ok(())) => Ok(()),
        _ => Err(()),
    }
}

async fn next_text(link: &mut GuestLink) -> Result<String, ConnectionCloseReason> {
    match link.next().await {
        Some(Ok(bytes)) => String::from_utf8(bytes).map_err(|_| ConnectionCloseReason::GuestRetry),
        Some(Err(_)) | None => Err(ConnectionCloseReason::GuestRetry),
    }
}

async fn to_window<S>(state: &ProductRouteState, socket: &mut S, text: String) -> Result<(), ()>
where
    S: Sink<Message> + Unpin,
{
    match timeout(
        state.settings.write_timeout(),
        socket.send(Message::Text(text.into())),
    )
    .await
    {
        Ok(Ok(())) => Ok(()),
        _ => Err(()),
    }
}

fn refused_from_window(text: &str) -> Option<nessa_protocol::protocol::OutgoingMessage> {
    let Ok(frame) = serde_json::from_str::<Value>(text) else {
        return None;
    };
    if frame["type"] != "req" {
        return None;
    }
    let id = frame["id"].as_str().unwrap_or_default();
    let method = frame["method"].as_str().unwrap_or_default();
    if id.starts_with(BRIDGE_REQUEST_PREFIX)
        || method.starts_with("connection.")
        || method.starts_with("guests.")
    {
        return Some(nothing_done(id, "invalid_request"));
    }
    None
}

enum Passage {
    Forward,
    Kept,
    RefreshRefused,
    Close(ConnectionCloseReason),
}

fn from_personal_gateway(text: &str) -> Passage {
    if !text.contains(BRIDGE_REQUEST_PREFIX)
        && !text.contains(nessa_product_values::events::CONNECTION_ENDED)
    {
        return Passage::Forward;
    }
    let Ok(frame) = serde_json::from_str::<Value>(text) else {
        return Passage::Forward;
    };
    if frame["type"] == "res"
        && frame["id"]
            .as_str()
            .is_some_and(|id| id.starts_with(BRIDGE_REQUEST_PREFIX))
    {
        return if frame["ok"] == true {
            Passage::Kept
        } else {
            Passage::RefreshRefused
        };
    }
    if frame["type"] == "event" && frame["event"] == nessa_product_values::events::CONNECTION_ENDED
    {
        let code = accepted_termination(&frame["payload"]).map(|termination| termination.code);
        return Passage::Close(bridged_close(code));
    }
    Passage::Forward
}

#[cfg(test)]
#[path = "../../tests/product/guest_bridge_route_tests.rs"]
mod tests;
