use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use base64::Engine as _;
use futures_util::{SinkExt, StreamExt};
use nessa_auth::application::ports::Clock;
use nessa_telemetry::{send_to, OutsideCall, ServiceAnswer, RUN_HEADER};
use ring::digest::{digest, SHA256};
use serde::{Deserialize, Serialize};
use tokio::net::TcpStream;
use tokio_tungstenite::{
    tungstenite::{
        client::IntoClientRequest, http::HeaderValue, protocol::WebSocketConfig, Error as WsError,
        Message as WsMessage,
    },
    MaybeTlsStream, WebSocketStream,
};
use url::Url;
use zeroize::Zeroizing;

use crate::nessa_cloud::domain::{AdmissionToken, CloudTier};
use crate::nessa_cloud::infrastructure::{
    bounded_body, parse_service_base, service_client, CloudGatewayIdentity, UnreadBody,
    SERVICE_ANSWERS_WITHIN,
};
use crate::nessa_cloud::webhooks::application::{
    ControlPlaneError, HooksControlClient, HooksInboxStream, HooksStreamConnector,
    RegisteredRemoteHook, SealedInboxDelivery, StreamError,
};
use crate::nessa_cloud::webhooks::domain::{HookId, QuotaSummary};

const SERVICE: &str = "hooks";
const REQUEST_AUTH_CONTEXT: &[u8] = b"nessa-hooks-req-v1\0";
const WS_CHALLENGE_CONTEXT: &[u8] = b"nessa-hooks-ws-v1\0";
const MAX_CONTROL_RESPONSE_BYTES: usize = 32 * 1024;
const MAX_WS_FRAME_BYTES: usize = 3 * 1024 * 1024;

pub struct SignedHooksHttpClient {
    http: reqwest::Client,
    identity: Arc<CloudGatewayIdentity>,
    clock: Arc<dyn Clock>,
}

impl SignedHooksHttpClient {
    pub fn new(
        identity: Arc<CloudGatewayIdentity>,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, ControlPlaneError> {
        let http = service_client("Nessa-Hooks-Client", SERVICE_ANSWERS_WITHIN)
            .map_err(|_| ControlPlaneError::UpstreamUnavailable)?;
        Ok(Self {
            http,
            identity,
            clock,
        })
    }

    fn sign_headers(
        &self,
        method: &str,
        path_and_query: &str,
        body: &[u8],
    ) -> Result<[(String, String); 4], ControlPlaneError> {
        let timestamp = self.clock.unix_milliseconds() / 1000;
        let nonce = random_nonce().map_err(|()| ControlPlaneError::UpstreamUnavailable)?;
        let sig_hex = sign_control_request(
            &self.identity,
            method,
            path_and_query,
            timestamp,
            &nonce,
            body,
        );
        Ok([
            (
                "x-nessa-gateway".to_owned(),
                self.identity.public_key().to_hex(),
            ),
            ("x-nessa-timestamp".to_owned(), timestamp.to_string()),
            ("x-nessa-nonce".to_owned(), nonce),
            ("x-nessa-signature".to_owned(), sig_hex),
        ])
    }
}

pub fn sign_control_request(
    identity: &CloudGatewayIdentity,
    method: &str,
    path_and_query: &str,
    timestamp: u64,
    nonce: &str,
    body: &[u8],
) -> String {
    let body_hash = digest(&SHA256, body);
    let mut msg = Vec::with_capacity(
        REQUEST_AUTH_CONTEXT.len() + method.len() + path_and_query.len() + nonce.len() + 64,
    );
    msg.extend_from_slice(REQUEST_AUTH_CONTEXT);
    msg.extend_from_slice(method.as_bytes());
    msg.push(0);
    msg.extend_from_slice(path_and_query.as_bytes());
    msg.push(0);
    msg.extend_from_slice(&timestamp.to_be_bytes());
    msg.extend_from_slice(nonce.as_bytes());
    msg.push(0);
    msg.extend_from_slice(body_hash.as_ref());
    hex::encode(identity.sign(&msg))
}

#[derive(Serialize)]
struct RegisterHookBody<'a> {
    inbox_pk: &'a str,
    admission_token: &'a str,
    require_signature_header: &'a str,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct RegisterHookResponse {
    ok: bool,
    hook_id: String,
    url: String,
    #[serde(default)]
    cell: Option<String>,
    #[serde(default)]
    tier: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct QuotaEnvelope {
    ok: bool,
    quota: WireQuotaSnapshot,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireQuotaSnapshot {
    tier: String,
    daily_ingest_used: u64,
    daily_ingest_limit: u64,
    daily_egress_used_bytes: u64,
    daily_egress_limit_bytes: u64,
    queued_events: u64,
    queued_events_limit: u64,
    queued_bytes: u64,
    queued_bytes_limit: u64,
}

#[derive(Deserialize)]
struct ErrorEnvelope {
    #[serde(default)]
    code: Option<String>,
    #[serde(default)]
    error: String,
}

fn classify_control_refusal(status: u16, code: Option<&str>, error: &str) -> ControlPlaneError {
    if status == 429 {
        return ControlPlaneError::QuotaExceeded;
    }
    if status == 401 {
        return ControlPlaneError::TokenRejected;
    }
    if status == 403 {
        if matches!(
            code,
            Some("quota_exceeded" | "max_hooks_reached" | "max_gateways_reached")
        ) || matches!(
            error.trim(),
            "maximum gateways reached for this account" | "maximum hooks reached for this gateway"
        ) {
            return ControlPlaneError::QuotaExceeded;
        }
        return ControlPlaneError::TokenRejected;
    }
    ControlPlaneError::UpstreamUnavailable
}

async fn bounded_response_bytes(response: ServiceAnswer) -> Result<Vec<u8>, ControlPlaneError> {
    bounded_body(response, MAX_CONTROL_RESPONSE_BYTES)
        .await
        .map_err(|unread| match unread {
            UnreadBody::Lost => ControlPlaneError::UpstreamUnavailable,
            UnreadBody::TooLarge => ControlPlaneError::InvalidResponse,
        })
}

fn build_endpoint_url(base_raw: &str, relative: &str) -> Result<(Url, String), ControlPlaneError> {
    let base = parse_service_base(base_raw).map_err(|_| ControlPlaneError::InvalidResponse)?;
    let joined = base
        .join(relative.trim_start_matches('/'))
        .map_err(|_| ControlPlaneError::InvalidResponse)?;
    let mut path_and_query = joined.path().to_owned();
    if let Some(q) = joined.query() {
        path_and_query.push('?');
        path_and_query.push_str(q);
    }
    Ok((joined, path_and_query))
}

#[async_trait]
impl HooksControlClient for SignedHooksHttpClient {
    async fn register_hook(
        &self,
        hooks_url: &str,
        inbox_public_key_hex: &str,
        admission_token: &AdmissionToken,
        required_signature_header: &str,
    ) -> Result<RegisteredRemoteHook, ControlPlaneError> {
        let (url, path_and_query) = build_endpoint_url(hooks_url, "v1/hooks")?;
        let payload = serde_json::to_vec(&RegisterHookBody {
            inbox_pk: inbox_public_key_hex,
            admission_token: admission_token.as_str(),
            require_signature_header: required_signature_header,
        })
        .map_err(|_| ControlPlaneError::InvalidResponse)?;
        let headers = self.sign_headers("POST", &path_and_query, &payload)?;
        let mut req = self
            .http
            .post(url)
            .header("content-type", "application/json")
            .body(payload);
        for (k, v) in headers {
            req = req.header(k, v);
        }
        let resp = send_to(SERVICE, req)
            .await
            .map_err(|_| ControlPlaneError::UpstreamUnavailable)?;
        let status = resp.status();
        let body = bounded_response_bytes(resp).await?;
        if status.as_u16() == 201 || status.is_success() {
            let parsed: RegisterHookResponse =
                serde_json::from_slice(&body).map_err(|_| ControlPlaneError::InvalidResponse)?;
            let _ = (&parsed.cell, &parsed.tier);
            if !parsed.ok {
                return Err(ControlPlaneError::InvalidResponse);
            }
            let _ = parse_service_base(&extract_origin(&parsed.url)?)
                .map_err(|_| ControlPlaneError::InvalidResponse)?;
            let hook_id =
                HookId::new(parsed.hook_id).map_err(|_| ControlPlaneError::InvalidResponse)?;
            return Ok(RegisteredRemoteHook {
                hook_id,
                url: parsed.url,
            });
        }
        let parsed_err = serde_json::from_slice::<ErrorEnvelope>(&body).ok();
        Err(classify_control_refusal(
            status.as_u16(),
            parsed_err.as_ref().and_then(|e| e.code.as_deref()),
            parsed_err.as_ref().map_or("", |e| e.error.as_str()),
        ))
    }

    async fn revoke_hook(
        &self,
        hooks_url: &str,
        hook_id: &HookId,
    ) -> Result<(), ControlPlaneError> {
        let relative = format!("v1/hooks/{}", hook_id.as_str());
        let (url, path_and_query) = build_endpoint_url(hooks_url, &relative)?;
        let headers = self.sign_headers("DELETE", &path_and_query, &[])?;
        let mut req = self.http.delete(url);
        for (k, v) in headers {
            req = req.header(k, v);
        }
        let resp = send_to(SERVICE, req)
            .await
            .map_err(|_| ControlPlaneError::UpstreamUnavailable)?;
        let status = resp.status().as_u16();
        let _ = bounded_response_bytes(resp).await;
        if status == 200 || status == 204 || status == 404 {
            return Ok(());
        }
        if status == 401 || status == 403 {
            return Err(ControlPlaneError::TokenRejected);
        }
        Err(ControlPlaneError::UpstreamUnavailable)
    }

    async fn fetch_quota(
        &self,
        hooks_url: &str,
    ) -> Result<Option<QuotaSummary>, ControlPlaneError> {
        let (url, path_and_query) = build_endpoint_url(hooks_url, "v1/quota")?;
        let headers = self.sign_headers("GET", &path_and_query, &[])?;
        let mut req = self.http.get(url);
        for (k, v) in headers {
            req = req.header(k, v);
        }
        let resp = send_to(SERVICE, req)
            .await
            .map_err(|_| ControlPlaneError::UpstreamUnavailable)?;
        let status = resp.status().as_u16();
        let body = bounded_response_bytes(resp).await?;
        if status == 404 {
            return Ok(None);
        }
        if status == 200 {
            let parsed: QuotaEnvelope =
                serde_json::from_slice(&body).map_err(|_| ControlPlaneError::InvalidResponse)?;
            if !parsed.ok {
                return Err(ControlPlaneError::InvalidResponse);
            }
            let tier = CloudTier::parse(&parsed.quota.tier)
                .map_err(|_| ControlPlaneError::InvalidResponse)?;
            let max_safe = crate::nessa_cloud::domain::MAX_EXPIRES_AT_SECONDS;
            if [
                parsed.quota.daily_ingest_used,
                parsed.quota.daily_ingest_limit,
                parsed.quota.daily_egress_used_bytes,
                parsed.quota.daily_egress_limit_bytes,
                parsed.quota.queued_events,
                parsed.quota.queued_events_limit,
                parsed.quota.queued_bytes,
                parsed.quota.queued_bytes_limit,
            ]
            .into_iter()
            .any(|value| value > max_safe)
            {
                return Err(ControlPlaneError::InvalidResponse);
            }
            return Ok(Some(QuotaSummary {
                tier,
                daily_ingest_used: parsed.quota.daily_ingest_used,
                daily_ingest_limit: parsed.quota.daily_ingest_limit,
                daily_egress_used_bytes: parsed.quota.daily_egress_used_bytes,
                daily_egress_limit_bytes: parsed.quota.daily_egress_limit_bytes,
                queued_events: parsed.quota.queued_events,
                queued_events_limit: parsed.quota.queued_events_limit,
                queued_bytes: parsed.quota.queued_bytes,
                queued_bytes_limit: parsed.quota.queued_bytes_limit,
            }));
        }
        if status == 401 || status == 403 {
            return Err(ControlPlaneError::TokenRejected);
        }
        Err(ControlPlaneError::UpstreamUnavailable)
    }
}

fn extract_origin(raw_url: &str) -> Result<String, ControlPlaneError> {
    let parsed = Url::parse(raw_url).map_err(|_| ControlPlaneError::InvalidResponse)?;
    let host = parsed
        .host_str()
        .ok_or(ControlPlaneError::InvalidResponse)?;
    match parsed.port() {
        Some(port) => Ok(format!("{}://{host}:{port}", parsed.scheme())),
        None => Ok(format!("{}://{host}", parsed.scheme())),
    }
}

pub struct BinaryWsStreamConnector {
    identity: Arc<CloudGatewayIdentity>,
}

impl BinaryWsStreamConnector {
    pub fn new(identity: Arc<CloudGatewayIdentity>) -> Self {
        Self { identity }
    }
}

#[async_trait]
impl HooksStreamConnector for BinaryWsStreamConnector {
    async fn connect(
        &self,
        hooks_url: &str,
        after_seq: u64,
    ) -> Result<Box<dyn HooksInboxStream>, StreamError> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let base = parse_service_base(hooks_url).map_err(|_| StreamError::Protocol)?;
        let mut ws_url = base
            .join("v1/inbox/stream")
            .map_err(|_| StreamError::Protocol)?;
        let ws_scheme = match ws_url.scheme() {
            "https" => "wss",
            "http" => "ws",
            _ => return Err(StreamError::Protocol),
        };
        ws_url
            .set_scheme(ws_scheme)
            .map_err(|_| StreamError::Protocol)?;

        let mut request = ws_url
            .as_str()
            .into_client_request()
            .map_err(|_| StreamError::Protocol)?;
        let call = OutsideCall::begin(SERVICE, "GET", &["inbox", "stream"]);
        let run_id = HeaderValue::from_str(&call.run_id()).map_err(|_| StreamError::Protocol)?;
        request.headers_mut().insert(RUN_HEADER, run_id);
        let limits = WebSocketConfig::default()
            .max_message_size(Some(MAX_WS_FRAME_BYTES))
            .max_frame_size(Some(MAX_WS_FRAME_BYTES));

        let (mut socket, _) = nessa_timer::clock::timeout(
            Duration::from_secs(15),
            tokio_tungstenite::connect_async_with_config(request, Some(limits), false),
        )
        .await
        .inspect_err(|_| call.failed("too_slow"))
        .map_err(|_| StreamError::Offline)?
        .inspect_err(|problem| match problem {
            WsError::Http(answer) => call.answered(answer.status().as_u16()),
            _ => call.failed("not_reached"),
        })
        .map_err(|_| StreamError::Offline)?;

        let challenge_msg = nessa_timer::clock::timeout(Duration::from_secs(10), socket.next())
            .await
            .inspect_err(|_| call.failed("too_slow"))
            .map_err(|_| StreamError::Offline)?
            .and_then(Result::ok)
            .ok_or_else(|| {
                call.failed("cut_off");
                StreamError::Offline
            })?;
        call.waits(false);

        let WsMessage::Binary(challenge_bytes) = challenge_msg else {
            return Err(StreamError::Protocol);
        };
        if challenge_bytes.len() != 33 || challenge_bytes[0] != 0x01 {
            return Err(StreamError::Protocol);
        }
        let mut challenge = [0u8; 32];
        challenge.copy_from_slice(&challenge_bytes[1..33]);

        let gateway_pk = self.identity.public_key();
        let gateway_pk_bytes = gateway_pk.as_bytes();
        let mut signed_msg = Vec::with_capacity(WS_CHALLENGE_CONTEXT.len() + 64);
        signed_msg.extend_from_slice(WS_CHALLENGE_CONTEXT);
        signed_msg.extend_from_slice(gateway_pk_bytes);
        signed_msg.extend_from_slice(&challenge);
        let signature = self.identity.sign(&signed_msg);

        let mut auth_frame = Vec::with_capacity(1 + 32 + 64 + 8);
        auth_frame.push(0x02);
        auth_frame.extend_from_slice(gateway_pk_bytes);
        auth_frame.extend_from_slice(&signature);
        auth_frame.extend_from_slice(&after_seq.to_be_bytes());

        socket
            .send(WsMessage::Binary(auth_frame.into()))
            .await
            .map_err(|_| StreamError::Offline)?;

        Ok(Box::new(LiveBinaryWsStream { socket }))
    }
}

struct LiveBinaryWsStream {
    socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
}

#[async_trait]
impl HooksInboxStream for LiveBinaryWsStream {
    async fn next_delivery(&mut self) -> Result<SealedInboxDelivery, StreamError> {
        loop {
            let next = self.socket.next().await.ok_or(StreamError::Offline)?;
            let message = next.map_err(|_| StreamError::Offline)?;
            match message {
                WsMessage::Binary(data) => {
                    return decode_delivery_frame(&data);
                }
                WsMessage::Ping(payload) => {
                    self.socket
                        .send(WsMessage::Pong(payload))
                        .await
                        .map_err(|_| StreamError::Offline)?;
                }
                WsMessage::Pong(_) => {}
                WsMessage::Close(_) => return Err(StreamError::Offline),
                _ => return Err(StreamError::Protocol),
            }
        }
    }

    async fn ack_sequences(&mut self, sequences: &[u64]) -> Result<(), StreamError> {
        if sequences.is_empty() {
            return Ok(());
        }
        for chunk in sequences.chunks(256) {
            let count = chunk.len() as u16;
            let mut frame = Vec::with_capacity(3 + chunk.len() * 8);
            frame.push(0x04);
            frame.extend_from_slice(&count.to_be_bytes());
            for &seq in chunk {
                frame.extend_from_slice(&seq.to_be_bytes());
            }
            self.socket
                .send(WsMessage::Binary(frame.into()))
                .await
                .map_err(|_| StreamError::Offline)?;
        }
        Ok(())
    }
}

pub fn decode_delivery_frame(data: &[u8]) -> Result<SealedInboxDelivery, StreamError> {
    if data.len() < 1 + 8 + 8 + 8 + 2 || data[0] != 0x03 {
        return Err(StreamError::Protocol);
    }
    let seq = u64::from_be_bytes(data[1..9].try_into().expect("slice len 8"));
    let received_at_seconds = u64::from_be_bytes(data[9..17].try_into().expect("slice len 8"));
    let mut key_id = [0u8; 8];
    key_id.copy_from_slice(&data[17..25]);
    let hook_len = u16::from_be_bytes([data[25], data[26]]) as usize;
    let hook_end = 27usize.saturating_add(hook_len);
    if hook_len == 0 || data.len() <= hook_end {
        return Err(StreamError::Protocol);
    }
    let hook_id = std::str::from_utf8(&data[27..hook_end])
        .map_err(|_| StreamError::Protocol)?
        .to_owned();
    let ciphertext = data[hook_end..].to_vec();
    Ok(SealedInboxDelivery {
        seq,
        received_at_seconds,
        key_id,
        hook_id,
        ciphertext,
    })
}

fn random_nonce() -> Result<String, ()> {
    let mut bytes = Zeroizing::new([0u8; 16]);
    getrandom::fill(bytes.as_mut()).map_err(|_| ())?;
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes.as_ref()))
}
