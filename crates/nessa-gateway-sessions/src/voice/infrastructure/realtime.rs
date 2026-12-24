use std::time::Duration;

use async_trait::async_trait;
use serde_json::{json, Value};

use crate::voice::application::{MintFailure, RealtimeProvider};
use crate::voice::decision::CallSetup;
use crate::voice::domain::{
    CallGrant, CallTransport, VoiceKey, MODEL, SECRET_SECONDS, TRANSCRIPTION_MODEL,
    TRANSCRIPTION_PROMPT, VOICE,
};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const CALL_TIMEOUT: Duration = Duration::from_secs(20);
const BODY_LIMIT: usize = 262_144;
const MAX_SECRET_BYTES: usize = 4096;
const MAX_URL_BYTES: usize = 2048;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RealtimeEndpoint {
    api_base: String,
    transport: CallTransport,
    call_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EndpointProblem {
    Unreadable,
    NotAllowed(String),
}

impl RealtimeEndpoint {
    pub fn openai() -> Self {
        Self {
            api_base: "https://api.openai.com".into(),
            transport: CallTransport::WebRtc,
            call_url: "https://api.openai.com/v1/realtime/calls".into(),
        }
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, EndpointProblem> {
        let value: Value =
            serde_json::from_slice(bytes).map_err(|_| EndpointProblem::Unreadable)?;
        let text = |name: &str| {
            value
                .get(name)
                .and_then(Value::as_str)
                .filter(|text| !text.is_empty() && text.len() <= MAX_URL_BYTES)
                .map(str::to_owned)
                .ok_or(EndpointProblem::Unreadable)
        };
        let api_base = text("apiBase")?.trim_end_matches('/').to_owned();
        let call_url = text("callUrl")?;
        let transport = match value.get("transport").and_then(Value::as_str) {
            Some("webrtc") => CallTransport::WebRtc,
            Some("scripted") => CallTransport::Scripted,
            _ => return Err(EndpointProblem::Unreadable),
        };
        for address in [&api_base, &call_url] {
            if !allowed(address) {
                return Err(EndpointProblem::NotAllowed(address.clone()));
            }
        }
        Ok(Self {
            api_base,
            transport,
            call_url,
        })
    }

    pub fn call_origin(&self) -> Option<String> {
        url::Url::parse(&self.call_url)
            .ok()
            .map(|url| url.origin().ascii_serialization())
    }
}

fn allowed(address: &str) -> bool {
    let Ok(url) = url::Url::parse(address) else {
        return false;
    };
    matches!(url.scheme(), "http" | "https" | "ws" | "wss")
        && match url.host() {
            Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
            Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
            _ => false,
        }
}

pub struct RealtimeHttps {
    endpoint: RealtimeEndpoint,
    client: reqwest::Client,
}

impl RealtimeHttps {
    pub fn new(endpoint: RealtimeEndpoint, https: reqwest::ClientBuilder) -> Option<Self> {
        https
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(CALL_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("Nessa")
            .build()
            .ok()
            .map(|client| Self { endpoint, client })
    }
}

#[async_trait]
impl RealtimeProvider for RealtimeHttps {
    async fn mint(&self, key: &VoiceKey, setup: &CallSetup) -> Result<CallGrant, MintFailure> {
        let mut response = self
            .client
            .post(format!(
                "{}/v1/realtime/client_secrets",
                self.endpoint.api_base
            ))
            .bearer_auth(key.expose())
            .json(&client_secret_request(setup))
            .send()
            .await
            .map_err(|_| MintFailure::Unreachable)?;
        let status = response.status().as_u16();
        let mut body = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|_| MintFailure::Unreachable)?
        {
            if body.len().saturating_add(chunk.len()) > BODY_LIMIT {
                return Err(MintFailure::Unreachable);
            }
            body.extend_from_slice(&chunk);
        }
        grant(&self.endpoint, status, &body)
    }
}

pub fn client_secret_request(setup: &CallSetup) -> Value {
    let tools: Vec<Value> = setup
        .tools
        .iter()
        .map(|tool| {
            json!({
                "type": "function",
                "name": tool.name,
                "description": tool.description,
                "parameters": tool.parameters,
            })
        })
        .collect();
    json!({
        "expires_after": { "anchor": "created_at", "seconds": SECRET_SECONDS },
        "session": {
            "type": "realtime",
            "model": MODEL,
            "instructions": setup.instructions,
            "tools": tools,
            "tool_choice": "auto",
            "audio": {
                "input": {
                    "transcription": { "model": TRANSCRIPTION_MODEL, "prompt": TRANSCRIPTION_PROMPT },
                    "turn_detection": { "type": "semantic_vad", "interrupt_response": true },
                },
                "output": { "voice": VOICE },
            },
        },
    })
}

pub fn grant(
    endpoint: &RealtimeEndpoint,
    status: u16,
    body: &[u8],
) -> Result<CallGrant, MintFailure> {
    match status {
        200..=299 => {}
        401 | 403 => return Err(MintFailure::Rejected),
        _ => return Err(MintFailure::Unreachable),
    }
    let value: Value = serde_json::from_slice(body).map_err(|_| MintFailure::Unreachable)?;
    let secret = value
        .get("value")
        .and_then(Value::as_str)
        .filter(|secret| !secret.is_empty() && secret.len() <= MAX_SECRET_BYTES)
        .ok_or(MintFailure::Unreachable)?;
    let expires_at_seconds = value
        .get("expires_at")
        .and_then(Value::as_u64)
        .ok_or(MintFailure::Unreachable)?;
    Ok(CallGrant {
        transport: endpoint.transport,
        call_url: endpoint.call_url.clone(),
        client_secret: secret.to_owned(),
        expires_at_ms: expires_at_seconds.saturating_mul(1000),
        model: MODEL.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_call_is_minted_with_both_tools_and_tidied_transcription() {
        let body = client_secret_request(&CallSetup::chat());
        assert_eq!(
            body["session"]["instructions"],
            crate::voice::domain::INSTRUCTIONS
        );
        let names: Vec<&str> = body["session"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| tool["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["send_to_agent", "stop_agent"]);
        assert_eq!(
            body["session"]["audio"]["input"]["transcription"]["model"],
            TRANSCRIPTION_MODEL
        );
        assert_eq!(body["expires_after"]["seconds"], SECRET_SECONDS);
    }

    #[test]
    fn a_decision_call_carries_its_brief_and_typed_tools() {
        let setup = CallSetup {
            instructions: "brief".into(),
            tools: crate::voice::decision::decisions_tools(),
        };
        let body = client_secret_request(&setup);
        assert_eq!(body["session"]["instructions"], "brief");
        let search = body["session"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|tool| tool["name"] == "search_files")
            .unwrap();
        assert_eq!(search["parameters"]["required"][0], "askId");
        assert_eq!(search["parameters"]["required"][1], "query");
    }

    #[test]
    fn an_openai_answer_is_a_secret_and_when_it_expires() {
        let body = br#"{"value":"ek_68af","expires_at":1756310470,"session":{"type":"realtime"}}"#;
        let grant = grant(&RealtimeEndpoint::openai(), 200, body).unwrap();
        assert_eq!(grant.client_secret, "ek_68af");
        assert_eq!(grant.expires_at_ms, 1_756_310_470_000);
        assert_eq!(grant.transport, CallTransport::WebRtc);
        assert_eq!(grant.call_url, "https://api.openai.com/v1/realtime/calls");
    }

    #[test]
    fn a_refused_key_and_everything_else_are_told_apart() {
        let openai = RealtimeEndpoint::openai();
        assert_eq!(grant(&openai, 401, b"{}"), Err(MintFailure::Rejected));
        assert_eq!(grant(&openai, 403, b"{}"), Err(MintFailure::Rejected));
        assert_eq!(grant(&openai, 500, b"{}"), Err(MintFailure::Unreachable));
        assert_eq!(grant(&openai, 302, b""), Err(MintFailure::Unreachable));
        assert_eq!(
            grant(&openai, 200, b"not json"),
            Err(MintFailure::Unreachable)
        );
        assert_eq!(
            grant(&openai, 200, br#"{"value":"","expires_at":1}"#),
            Err(MintFailure::Unreachable)
        );
        assert_eq!(
            grant(&openai, 200, br#"{"value":"ek"}"#),
            Err(MintFailure::Unreachable)
        );
    }

    #[test]
    fn a_provider_file_may_point_only_at_this_machine_unencrypted() {
        let local = br#"{"apiBase":"http://127.0.0.1:4100/","transport":"scripted","callUrl":"ws://127.0.0.1:4100/realtime"}"#;
        let endpoint = RealtimeEndpoint::parse(local).unwrap();
        assert_eq!(endpoint.api_base, "http://127.0.0.1:4100");
        assert_eq!(endpoint.transport, CallTransport::Scripted);
        assert_eq!(
            endpoint.call_origin().as_deref(),
            Some("ws://127.0.0.1:4100")
        );
        let remote = br#"{"apiBase":"http://example.com","transport":"scripted","callUrl":"ws://127.0.0.1:1/r"}"#;
        assert_eq!(
            RealtimeEndpoint::parse(remote),
            Err(EndpointProblem::NotAllowed("http://example.com".into()))
        );
        let elsewhere = br#"{"apiBase":"https://api.example.com","transport":"webrtc","callUrl":"https://127.0.0.1:1/c"}"#;
        assert_eq!(
            RealtimeEndpoint::parse(elsewhere),
            Err(EndpointProblem::NotAllowed(
                "https://api.example.com".into()
            ))
        );
        let named = br#"{"apiBase":"http://localhost:1","transport":"scripted","callUrl":"ws://127.0.0.1:1/r"}"#;
        assert!(matches!(
            RealtimeEndpoint::parse(named),
            Err(EndpointProblem::NotAllowed(_))
        ));
        let unknown = br#"{"apiBase":"https://127.0.0.1:1","transport":"carrier-pigeon","callUrl":"wss://127.0.0.1:1"}"#;
        assert_eq!(
            RealtimeEndpoint::parse(unknown),
            Err(EndpointProblem::Unreadable)
        );
        assert_eq!(
            RealtimeEndpoint::parse(b"[]"),
            Err(EndpointProblem::Unreadable)
        );
    }
}
