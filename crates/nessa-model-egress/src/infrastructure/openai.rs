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
use crate::domain::{RequestId, UsageReport};

pub const DEFAULT_BASE: &str = "https://api.openai.com/v1";

const FINAL_EVENTS: [&str; 3] = [
    "response.completed",
    "response.incomplete",
    "response.failed",
];

pub struct OpenaiGateway {
    client: reqwest::Client,
    base: String,
    wire: Arc<dyn UsageWire>,
}

impl OpenaiGateway {
    pub fn new(base: impl Into<String>) -> Self {
        Self {
            client: upstream::client(),
            base: base.into(),
            wire: Arc::new(OpenaiWire),
        }
    }
}

struct OpenaiWire;

pub fn report(usage: &Value) -> UsageReport {
    UsageReport {
        input_total: count(usage.get("input_tokens")),
        cache_read: count(usage.pointer("/input_tokens_details/cached_tokens")),
        cache_write_total: count(usage.pointer("/input_tokens_details/cache_write_tokens")),
        cache_write_by_ttl: None,
        output: count(usage.get("output_tokens")),
        reasoning: count(usage.pointer("/output_tokens_details/reasoning_tokens")),
        server_tool_uses: count(None),
    }
}

fn event_type(event: &SseEvent) -> Option<String> {
    if !event.event.is_empty() {
        return Some(event.event.clone());
    }
    serde_json::from_str::<Value>(&event.data)
        .ok()?
        .get("type")?
        .as_str()
        .map(str::to_owned)
}

impl UsageWire for OpenaiWire {
    fn auth(&self, key: &ProviderKey) -> (&'static str, String) {
        ("authorization", format!("Bearer {}", key.expose()))
    }

    fn probe_path(&self) -> &'static str {
        "/models"
    }

    fn models_path(&self) -> &'static str {
        "/models"
    }

    fn probe_headers(&self) -> &'static [(&'static str, &'static str)] {
        &[]
    }

    fn probe_verdict(&self, status: u16) -> KeyProbe {
        match status {
            200..=299 | 403 => KeyProbe::Accepted,
            401 => KeyProbe::Rejected,
            _ => KeyProbe::Unanswered,
        }
    }

    fn request_id_header(&self) -> &'static str {
        "x-request-id"
    }

    fn keeps(&self, event: &SseEvent) -> bool {
        event_type(event).is_some_and(|kind| FINAL_EVENTS.contains(&kind.as_str()))
    }

    fn usage_in_events(&self, events: &[SseEvent]) -> UpstreamUsage {
        for event in events.iter().rev() {
            let Ok(data) = serde_json::from_str::<Value>(&event.data) else {
                return UpstreamUsage::Missing;
            };
            if let Some(usage) = data
                .pointer("/response/usage")
                .filter(|usage| usage.is_object())
            {
                return UpstreamUsage::Reported(report(usage));
            }
        }
        UpstreamUsage::Missing
    }

    fn usage_in_body(&self, body: &Value) -> UpstreamUsage {
        match body.get("usage") {
            Some(usage) if usage.is_object() => UpstreamUsage::Reported(report(usage)),
            _ => UpstreamUsage::Missing,
        }
    }
}

#[async_trait]
impl ModelGateway for OpenaiGateway {
    fn provider(&self) -> EgressProvider {
        EgressProvider::Openai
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
