use std::pin::Pin;
use std::task::{Context, Poll};

use bytes::Bytes;
use futures_util::stream::{BoxStream, Stream, StreamExt};
use serde_json::Value;
use tokio::sync::oneshot;

use super::sse::{SseEvent, SseReader};
use crate::application::{
    KeyProbe, ProviderKey, UpstreamExchange, UpstreamFailure, UpstreamRequest, UpstreamUsage,
};
use crate::domain::{Reported, RequestId};

pub(crate) const MAX_WHOLE_BODY: usize = 64 * 1024 * 1024;

pub(crate) trait UsageWire: Send + Sync + 'static {
    fn auth(&self, key: &ProviderKey) -> (&'static str, String);
    fn probe_path(&self) -> &'static str;
    fn probe_headers(&self) -> &'static [(&'static str, &'static str)];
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

struct Metered {
    inner: BoxStream<'static, reqwest::Result<Bytes>>,
    wire: std::sync::Arc<dyn UsageWire>,
    streamed: bool,
    reader: SseReader,
    events: Vec<SseEvent>,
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
                    let mut fresh = Vec::new();
                    this.reader.push(&chunk, &mut fresh);
                    let wire = std::sync::Arc::clone(&this.wire);
                    this.events
                        .extend(fresh.into_iter().filter(|event| wire.keeps(event)));
                } else if this.whole.len() + chunk.len() <= MAX_WHOLE_BODY {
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

pub(crate) async fn probe(
    client: &reqwest::Client,
    base: &str,
    wire: &dyn UsageWire,
    key: &ProviderKey,
) -> KeyProbe {
    let url = format!("{}{}", base.trim_end_matches('/'), wire.probe_path());
    let (header, value) = wire.auth(key);
    let mut builder = client.get(url).header(header, value).timeout(PROBE_WITHIN);
    for (name, value) in wire.probe_headers() {
        builder = builder.header(*name, *value);
    }
    match builder.send().await {
        Ok(response) if response.status().is_success() => KeyProbe::Accepted,
        Ok(response) if matches!(response.status().as_u16(), 401 | 403) => KeyProbe::Rejected,
        _ => KeyProbe::Unanswered,
    }
}
