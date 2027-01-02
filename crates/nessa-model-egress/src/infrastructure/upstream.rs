use std::pin::Pin;
use std::task::{Context, Poll};

use bytes::Bytes;
use futures_util::stream::{BoxStream, Stream, StreamExt};
use serde_json::Value;
use tokio::sync::oneshot;

use super::sse::{SseEvent, SseReader};
use crate::application::{
    KeyModels, KeyProbe, ProviderKey, UpstreamExchange, UpstreamFailure, UpstreamRequest,
    UpstreamUsage,
};
use crate::domain::{Reported, RequestId};

pub(crate) const MAX_WHOLE_BODY: usize = 64 * 1024 * 1024;

pub(crate) trait UsageWire: Send + Sync + 'static {
    fn auth(&self, key: &ProviderKey) -> (&'static str, String);
    fn probe_path(&self) -> &'static str;
    fn models_path(&self) -> &'static str;
    fn probe_headers(&self) -> &'static [(&'static str, &'static str)];
    fn probe_verdict(&self, status: u16) -> KeyProbe;
    fn request_id_header(&self) -> &'static str;
    fn keeps(&self, event: &SseEvent) -> bool;
    fn usage_in_events(&self, events: &[SseEvent]) -> UpstreamUsage;
    fn usage_in_body(&self, body: &Value) -> UpstreamUsage;
}

pub(crate) fn count(value: Option<&Value>) -> Reported {
    value
        .and_then(Value::as_u64)
        .map_or(Reported::Absent, Reported::Count)
}

pub(crate) const UPSTREAM_IDLE: std::time::Duration = std::time::Duration::from_secs(15 * 60);
const PROBE_WITHIN: std::time::Duration = std::time::Duration::from_secs(20);
const MODELS_WITHIN: std::time::Duration = std::time::Duration::from_secs(5);
const MAX_MODELS_BODY: usize = 4 * 1024 * 1024;

pub(crate) fn client() -> reqwest::Client {
    let _ = rustls::crypto::ring::default_provider().install_default();
    reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(10))
        .read_timeout(UPSTREAM_IDLE)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("a TLS client builds")
}

pub(crate) async fn forward(
    client: &reqwest::Client,
    base: &str,
    wire: std::sync::Arc<dyn UsageWire>,
    request: UpstreamRequest,
    key: ProviderKey,
    idempotency: RequestId,
) -> Result<UpstreamExchange, UpstreamFailure> {
    let url = format!("{}{}", base.trim_end_matches('/'), request.path);
    let method = reqwest::Method::from_bytes(request.method.as_bytes())
        .map_err(|_| UpstreamFailure::NotSent)?;
    let mut builder = client.request(method, url);
    for (name, value) in &request.headers {
        builder = builder.header(name, value);
    }
    let (header, value) = wire.auth(&key);
    builder = builder
        .header(header, value)
        .header("idempotency-key", idempotency.to_string());
    if !request.body.is_empty() {
        builder = builder.body(request.body.clone());
    }
    let response = builder.send().await.map_err(|error| {
        if error.is_connect() || error.is_builder() {
            UpstreamFailure::NotSent
        } else {
            UpstreamFailure::Lost
        }
    })?;
    let status = response.status().as_u16();
    let headers: Vec<(String, String)> = response
        .headers()
        .iter()
        .filter_map(|(name, value)| {
            Some((name.as_str().to_owned(), value.to_str().ok()?.to_owned()))
        })
        .collect();
    let provider_request_id = response
        .headers()
        .get(wire.request_id_header())
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let streamed = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|kind| kind.starts_with("text/event-stream"));
    let (usage_sender, usage) = oneshot::channel();
    let body = Metered {
        inner: response.bytes_stream().boxed(),
        wire,
        streamed,
        reader: SseReader::default(),
        events: Vec::new(),
        kept_event_bytes: 0,
        whole: Vec::new(),
        oversized: false,
        sender: Some(usage_sender),
    };
    Ok(UpstreamExchange {
        status,
        headers,
        provider_request_id,
        body: body.boxed(),
        usage,
    })
}

const MAX_KEPT_EVENTS: usize = 16_384;

struct Metered {
    inner: BoxStream<'static, reqwest::Result<Bytes>>,
    wire: std::sync::Arc<dyn UsageWire>,
    streamed: bool,
    reader: SseReader,
    events: Vec<SseEvent>,
    kept_event_bytes: usize,
    whole: Vec<u8>,
    oversized: bool,
    sender: Option<oneshot::Sender<UpstreamUsage>>,
}

impl Metered {
    fn finish(&mut self, cut: bool) {
        let Some(sender) = self.sender.take() else {
            return;
        };
        let usage = if cut || self.oversized {
            UpstreamUsage::Missing
        } else if self.streamed {
            self.wire.usage_in_events(&self.events)
        } else {
            match serde_json::from_slice::<Value>(&self.whole) {
                Ok(body) => self.wire.usage_in_body(&body),
                Err(_) => UpstreamUsage::Missing,
            }
        };
        let _ = sender.send(usage);
    }
}

impl Stream for Metered {
    type Item = Result<Bytes, UpstreamFailure>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        if self.sender.is_none() {
            return Poll::Ready(None);
        }
        match self.inner.poll_next_unpin(context) {
            Poll::Pending => Poll::Pending,
            Poll::Ready(None) => {
                self.finish(false);
                Poll::Ready(None)
            }
            Poll::Ready(Some(Err(_))) => {
                self.finish(true);
                Poll::Ready(Some(Err(UpstreamFailure::Lost)))
            }
            Poll::Ready(Some(Ok(chunk))) => {
                let this = &mut *self;
                if this.streamed {
                    if !this.oversized {
                        let mut fresh = Vec::new();
                        this.reader.push(&chunk, &mut fresh);
                        if this.reader.overflowed() {
                            this.oversized = true;
                            this.events = Vec::new();
                            this.kept_event_bytes = 0;
                        } else {
                            let wire = std::sync::Arc::clone(&this.wire);
                            for event in fresh.into_iter().filter(|event| wire.keeps(event)) {
                                let event_bytes =
                                    event.event.len().saturating_add(event.data.len());
                                let next_bytes = this.kept_event_bytes.saturating_add(event_bytes);
                                if this.events.len() >= MAX_KEPT_EVENTS
                                    || next_bytes > MAX_WHOLE_BODY
                                {
                                    this.oversized = true;
                                    this.events = Vec::new();
                                    this.kept_event_bytes = 0;
                                    break;
                                }
                                this.kept_event_bytes = next_bytes;
                                this.events.push(event);
                            }
                        }
                    }
                } else if !this.oversized
                    && this.whole.len().saturating_add(chunk.len()) <= MAX_WHOLE_BODY
                {
                    this.whole.extend_from_slice(&chunk);
                } else {
                    this.oversized = true;
                    this.whole = Vec::new();
                }
                Poll::Ready(Some(Ok(chunk)))
            }
        }
    }
}

impl Drop for Metered {
    fn drop(&mut self) {
        self.finish(true);
    }
}

fn asking(
    client: &reqwest::Client,
    base: &str,
    path: &str,
    wire: &dyn UsageWire,
    key: &ProviderKey,
) -> reqwest::RequestBuilder {
    let (header, value) = wire.auth(key);
    wire.probe_headers().iter().fold(
        client
            .get(format!("{}{path}", base.trim_end_matches('/')))
            .header(header, value),
        |builder, (name, value)| builder.header(*name, *value),
    )
}

pub(crate) async fn probe(
    client: &reqwest::Client,
    base: &str,
    wire: &dyn UsageWire,
    key: &ProviderKey,
) -> KeyProbe {
    let asked = asking(client, base, wire.probe_path(), wire, key).timeout(PROBE_WITHIN);
    match asked.send().await {
        Ok(response) => wire.probe_verdict(response.status().as_u16()),
        Err(_) => KeyProbe::Unanswered,
    }
}

pub(crate) async fn models(
    client: &reqwest::Client,
    base: &str,
    wire: &dyn UsageWire,
    key: &ProviderKey,
) -> KeyModels {
    let asked = asking(client, base, wire.models_path(), wire, key).timeout(MODELS_WITHIN);
    let Ok(response) = asked.send().await else {
        return KeyModels::Unknown;
    };
    if response.status() != reqwest::StatusCode::OK {
        return KeyModels::Unknown;
    }
    let mut body = Vec::new();
    let mut chunks = response.bytes_stream();
    while let Some(chunk) = chunks.next().await {
        match chunk {
            Ok(chunk) if body.len() + chunk.len() <= MAX_MODELS_BODY => {
                body.extend_from_slice(&chunk);
            }
            _ => return KeyModels::Unknown,
        }
    }
    serde_json::from_slice::<ModelPage>(&body).map_or(KeyModels::Unknown, ModelPage::whole)
}

#[derive(serde::Deserialize)]
struct ModelPage {
    data: Vec<ModelRow>,
    #[serde(default)]
    has_more: bool,
}

#[derive(serde::Deserialize)]
struct ModelRow {
    id: String,
}

impl ModelPage {
    fn whole(self) -> KeyModels {
        if self.has_more || self.data.is_empty() {
            return KeyModels::Unknown;
        }
        KeyModels::Listed(self.data.into_iter().map(|row| row.id).collect())
    }
}
