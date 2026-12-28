use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_launch::spec::EgressProvider;
use serde_json::Value;

use super::sse::SseEvent;
use super::upstream::{self, count, UsageWire};
use crate::application::{
    KeyModels, KeyProbe, ModelGateway, ProviderKey, UpstreamExchange, UpstreamFailure,
    UpstreamRequest, UpstreamUsage,
};
use crate::domain::{CacheTtl, Reported, RequestId, UsageReport};

pub const DEFAULT_BASE: &str = "https://api.anthropic.com";

pub struct AnthropicGateway {
    client: reqwest::Client,
    base: String,
    wire: Arc<dyn UsageWire>,
}

impl AnthropicGateway {
    pub fn new(base: impl Into<String>) -> Self {
        Self {
            client: upstream::client(),
            base: base.into(),
            wire: Arc::new(AnthropicWire),
        }
    }
}

struct AnthropicWire;

fn merge(into: &mut serde_json::Map<String, Value>, usage: &Value) {
    if let Some(fields) = usage.as_object() {
        for (name, value) in fields {
            if !value.is_null() {
                into.insert(name.clone(), value.clone());
            }
        }
    }
}

pub fn report(usage: &Value) -> UsageReport {
    let cache_write_by_ttl = usage
        .get("cache_creation")
        .and_then(Value::as_object)
        .map(|split| {
            [
                ("ephemeral_5m_input_tokens", CacheTtl::M5),
                ("ephemeral_1h_input_tokens", CacheTtl::H1),
            ]
            .into_iter()
            .filter_map(|(field, ttl)| {
                split
                    .get(field)
                    .and_then(Value::as_u64)
                    .map(|count| (ttl, count))
            })
            .collect()
        });
    UsageReport {
        input_total: count(usage.get("input_tokens")),
        cache_read: count(usage.get("cache_read_input_tokens")),
        cache_write_total: count(usage.get("cache_creation_input_tokens")),
        cache_write_by_ttl,
        output: count(usage.get("output_tokens")),
        reasoning: Reported::Absent,
        server_tool_uses: count(usage.pointer("/server_tool_use/web_search_requests")),
    }
}

impl UsageWire for AnthropicWire {
    fn auth(&self, key: &ProviderKey) -> (&'static str, String) {
        ("x-api-key", key.expose().to_owned())
    }

    fn probe_path(&self) -> &'static str {
        "/v1/models?limit=1"
    }

    fn models_path(&self) -> &'static str {
        "/v1/models?limit=1000"
    }

    fn probe_headers(&self) -> &'static [(&'static str, &'static str)] {
        &[("anthropic-version", "2023-06-01")]
    }

    fn probe_verdict(&self, status: u16) -> KeyProbe {
        match status {
            200..=299 => KeyProbe::Accepted,
            401 | 403 => KeyProbe::Rejected,
            _ => KeyProbe::Unanswered,
        }
    }

    fn request_id_header(&self) -> &'static str {
        "request-id"
    }

    fn keeps(&self, event: &SseEvent) -> bool {
        matches!(
            event.event.as_str(),
            "message_start" | "message_delta" | "message_stop"
        )
    }

    fn usage_in_events(&self, events: &[SseEvent]) -> UpstreamUsage {
        let mut usage = serde_json::Map::new();
        let mut stopped = false;
        for event in events {
            let Ok(data) = serde_json::from_str::<Value>(&event.data) else {
                return UpstreamUsage::Missing;
            };
            match event.event.as_str() {
                "message_start" => {
                    if let Some(found) = data.pointer("/message/usage") {
                        merge(&mut usage, found);
                    }
                }
                "message_delta" => {
                    if let Some(found) = data.get("usage") {
                        merge(&mut usage, found);
                    }
                }
                "message_stop" => stopped = true,
                _ => {}
            }
        }
        if !stopped || usage.is_empty() {
            return UpstreamUsage::Missing;
        }
        UpstreamUsage::Reported(report(&Value::Object(usage)))
    }

    fn usage_in_body(&self, body: &Value) -> UpstreamUsage {
        match body.get("usage") {
            Some(usage) if usage.is_object() => UpstreamUsage::Reported(report(usage)),
            _ => UpstreamUsage::Missing,
        }
    }
}

#[async_trait]
impl ModelGateway for AnthropicGateway {
    fn provider(&self) -> EgressProvider {
        EgressProvider::Anthropic
    }

    async fn probe(&self, key: &ProviderKey) -> KeyProbe {
        upstream::probe(&self.client, &self.base, self.wire.as_ref(), key).await
    }

    async fn models(&self, key: &ProviderKey) -> KeyModels {
        upstream::models(&self.client, &self.base, self.wire.as_ref(), key).await
    }

    async fn forward(
        &self,
        request: UpstreamRequest,
        key: ProviderKey,
        idempotency: RequestId,
    ) -> Result<UpstreamExchange, UpstreamFailure> {
        upstream::forward(
            &self.client,
            &self.base,
            Arc::clone(&self.wire),
            request,
            key,
            idempotency,
        )
        .await
    }
}
