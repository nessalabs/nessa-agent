use super::guest_dial::bridge_admits;
use super::org_link::ServiceLinks;
use super::socket::{close_session, failure, sign_in, BearerProof, SignedIn, SignedInSession};
use super::state::ProductRouteState;
use crate::guest_bridge::application::{BridgeEnd, DialFailure, GuestBridges, GuestLink};
use axum::extract::ws::Message;
use axum::Error;
use futures_util::{Sink, SinkExt, Stream, StreamExt};
use nessa_auth::domain::pairing::DeviceKey;
use nessa_protocol::product::generated::{
    product_event, GuestRefreshParams, SessionAuthenticateParams, PRODUCT_HANDSHAKE_METHOD,
    PRODUCT_VERSION,
};
use nessa_protocol::product::handshake::accepted_termination;
use nessa_protocol::product_contract::generated::SessionCloseReason;
use nessa_protocol::protocol::RequestFrame;
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::{interval, timeout, MissedTickBehavior};

pub const BRIDGE_REQUEST_PREFIX: &str = "nessa-l:";

const CREDENTIAL_RECHECK: Duration = Duration::from_secs(30);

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
) -> Option<SessionCloseReason>
where
    S: Stream<Item = Result<Message, Error>> + Sink<Message> + Unpin + Send + 'static,
{
    let signed = sign_in(socket, state, &BearerProof).await?;
    let SignedIn::Session(signed) = signed else {
        return Some(SessionCloseReason::GuestEnded);
    };
    let SignedInSession {
        request_id,
        session,
        journal: _journal,
        handshake,
        ..
    } = *signed;
    if bridge_admits(state, &session).await.is_err() {
        return Some(SessionCloseReason::GuestRetry);
    }
    let (Some(bridges), Some(service)) = (
        state.accounts.bridges.clone(),
        state.conversation.service.as_ref(),
    ) else {
        return Some(SessionCloseReason::GuestRetry);
    };
    let Some(lease) = bridges
        .open_bridge(&ServiceLinks(service), &gateway)
        .await
    else {
        return Some(SessionCloseReason::GuestRetry);
    };
    let _open = OpenBridge {
        bridges: bridges.clone(),
        gateway,
        id: lease.id,
    };
    let mut ended = lease.ended;
    let mut refreshes = lease.refreshes;
    let statement = lease.route.statement.clone();
    let mut link = match bridges.dialer().dial(lease.route).await {
        Ok(link) => link,
        Err(DialFailure::Away) => return Some(SessionCloseReason::GuestAway),
        Err(DialFailure::Unreachable) => return Some(SessionCloseReason::GuestRetry),
    };
    let handshake_timeout = state.settings.handshake_timeout();
    let ready = timeout(
        handshake_timeout,
        authenticate_on(&mut link, &request_id, statement, handshake.client, handshake.surface),
    )
    .await
    .unwrap_or(Err(SessionCloseReason::GuestRetry));
    let ready = match ready {
        Ok(ready) => ready,
        Err(reason) => return Some(reason),
    };
    if to_window(state, socket, ready).await.is_err() {
        return None;
    }
    let mut recheck = interval(CREDENTIAL_RECHECK);
    recheck.set_missed_tick_behavior(MissedTickBehavior::Delay);
    recheck.tick().await;
    let mut refresh_sequence = 0_u64;
    loop {
        tokio::select! {
            incoming = socket.next() => match incoming {
                Some(Ok(Message::Text(text))) => {
                    match from_window(text.as_str()) {
                        Ok(()) => {
                            if link.send(text.as_str().as_bytes().to_vec()).await.is_err() {
                                return Some(SessionCloseReason::GuestRetry);
                            }
                        }
                        Err(id) => {
                            let refusal = failure(&id, "invalid_request");
                            let Ok(text) = refusal.to_wire_text() else {
                                return Some(SessionCloseReason::GuestRetry);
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
                        return Some(SessionCloseReason::GuestRetry);
                    };
                    match from_personal_gateway(&text) {
                        Passage::Forward => {
                            if to_window(state, socket, text).await.is_err() {
                                return None;
                            }
                        }
                        Passage::Kept => {}
                        Passage::Close(reason) => return Some(reason),
                    }
                }
                Some(Err(_)) | None => return Some(SessionCloseReason::GuestRetry),
            },
            changed = ended.changed() => {
                let end = if changed.is_ok() { *ended.borrow() } else { None };
                match end {
                    Some(BridgeEnd::RefreshRefused) => return Some(SessionCloseReason::GuestRetry),
                    Some(BridgeEnd::Replaced | BridgeEnd::HungUp) => {
                        return Some(SessionCloseReason::GuestEnded)
                    }
                    None if changed.is_err() => return Some(SessionCloseReason::GuestEnded),
                    None => {}
                }
            },
            refreshed = refreshes.recv() => {
                let Some(statement) = refreshed else {
                    return Some(SessionCloseReason::GuestEnded);
                };
                refresh_sequence += 1;
                let id = format!("{BRIDGE_REQUEST_PREFIX}{refresh_sequence}");
                let Some(bytes) = RequestFrame::new(&id, "guest.refresh", &GuestRefreshParams { statement })
                    .ok()
                    .and_then(|frame| serde_json::to_vec(&frame).ok())
                else {
                    return Some(SessionCloseReason::GuestRetry);
                };
                if link.send(bytes).await.is_err() {
                    return Some(SessionCloseReason::GuestRetry);
                }
            },
            _ = recheck.tick() => {
                if let Err(code) = bridge_admits(state, &session).await {
                    if code != "temporarily_unavailable" {
                        let _ = link.close().await;
                        return Some(SessionCloseReason::CredentialRevoked);
                    }
                }
            },
        }
    }
}

async fn authenticate_on(
    link: &mut GuestLink,
    request_id: &str,
    statement: String,
    client: Value,
    surface: Value,
) -> Result<String, SessionCloseReason> {
    let challenge = next_text(link).await?;
    let challenge: Value =
        serde_json::from_str(&challenge).map_err(|_| SessionCloseReason::GuestRetry)?;
    let nonce = (challenge["type"] == "event" && challenge["event"] == "session.challenge")
        .then(|| challenge["payload"]["nonce"].as_str())
        .flatten()
        .ok_or(SessionCloseReason::GuestRetry)?
        .to_owned();
    let params = SessionAuthenticateParams {
        min_version: PRODUCT_VERSION,
        max_version: PRODUCT_VERSION,
        nonce,
        credential: statement,
        client: serde_json::from_value(client).map_err(|_| SessionCloseReason::GuestRetry)?,
        surface: serde_json::from_value(surface).map_err(|_| SessionCloseReason::GuestRetry)?,
    };
    let bytes = RequestFrame::new(request_id, PRODUCT_HANDSHAKE_METHOD, &params)
        .ok()
        .and_then(|frame| serde_json::to_vec(&frame).ok())
        .ok_or(SessionCloseReason::GuestRetry)?;
    link.send(bytes)
        .await
        .map_err(|_| SessionCloseReason::GuestRetry)?;
    loop {
        let answer = next_text(link).await?;
        let parsed: Value =
            serde_json::from_str(&answer).map_err(|_| SessionCloseReason::GuestRetry)?;
        if parsed["type"] == "res" && parsed["id"] == request_id {
            if parsed["ok"] == true {
                return Ok(answer);
            }
            continue;
        }
        if let Passage::Close(reason) = from_personal_gateway(&answer) {
            return Err(reason);
        }
    }
}

async fn next_text(link: &mut GuestLink) -> Result<String, SessionCloseReason> {
    match link.next().await {
        Some(Ok(bytes)) => String::from_utf8(bytes).map_err(|_| SessionCloseReason::GuestRetry),
        Some(Err(_)) | None => Err(SessionCloseReason::GuestRetry),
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

fn from_window(text: &str) -> Result<(), String> {
    let Ok(frame) = serde_json::from_str::<Value>(text) else {
        return Ok(());
    };
    if frame["type"] != "req" {
        return Ok(());
    }
    let id = frame["id"].as_str().unwrap_or_default();
    let method = frame["method"].as_str().unwrap_or_default();
    if id.starts_with(BRIDGE_REQUEST_PREFIX)
        || method.starts_with("session.")
        || method.starts_with("guest.")
    {
        return Err(id.to_owned());
    }
    Ok(())
}

enum Passage {
    Forward,
    Kept,
    Close(SessionCloseReason),
}

fn from_personal_gateway(text: &str) -> Passage {
    if !text.contains(BRIDGE_REQUEST_PREFIX) && !text.contains(product_event::SESSION_TERMINATED) {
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
            Passage::Close(SessionCloseReason::GuestRetry)
        };
    }
    if frame["type"] == "event" && frame["event"] == product_event::SESSION_TERMINATED {
        let code = accepted_termination(&frame["payload"]).map(|termination| termination.code);
        return Passage::Close(bridged_close(code));
    }
    Passage::Forward
}

pub fn bridged_close(code: Option<SessionCloseReason>) -> SessionCloseReason {
    match code {
        Some(
            SessionCloseReason::AuthenticationFailed
            | SessionCloseReason::CredentialRevoked
            | SessionCloseReason::AuthorizationLost
            | SessionCloseReason::ProtocolIncompatible
            | SessionCloseReason::GuestEnded,
        ) => SessionCloseReason::GuestEnded,
        Some(SessionCloseReason::GuestAway) => SessionCloseReason::GuestAway,
        None
        | Some(
            SessionCloseReason::CredentialExpired
            | SessionCloseReason::HandshakeTimeout
            | SessionCloseReason::TemporaryUnavailable
            | SessionCloseReason::GatewayRestarting
            | SessionCloseReason::GatewayOverloaded
            | SessionCloseReason::ServerShutdown
            | SessionCloseReason::TransportInterrupted
            | SessionCloseReason::GuestRetry,
        ) => SessionCloseReason::GuestRetry,
    }
}

#[cfg(test)]
#[path = "guest_bridge_route_tests.rs"]
mod tests;
