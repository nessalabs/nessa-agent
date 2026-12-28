use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use async_trait::async_trait;
use bytes::Bytes;
use futures_util::stream::{self, StreamExt};
use nessa_agent_launch::spec::EgressProvider;
use tokio::sync::oneshot;

use crate::application::{
    KeyModels, KeyProbe, ModelGateway, ProviderKey, UpstreamExchange, UpstreamFailure,
    UpstreamRequest, UpstreamUsage,
};
use crate::domain::{Reported, RequestId, UsageReport};

#[derive(Clone, Debug)]
pub enum FakeAnswer {
    Usage(UsageReport),
    Cut,
    NotSent,
    Lost,
    Status(u16),
    Delayed(Duration, Box<FakeAnswer>),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FakeSeen {
    pub idempotency: RequestId,
    pub key: String,
    pub path: String,
    pub model: String,
    pub provider_request_id: String,
    pub headers: Vec<(String, String)>,
    pub body: bytes::Bytes,
}

pub struct FakeGateway {
    provider: EgressProvider,
    script: Mutex<VecDeque<FakeAnswer>>,
    seen: Mutex<Vec<FakeSeen>>,
    probes: Mutex<Vec<(String, KeyProbe)>>,
    models: Mutex<KeyModels>,
    listings: AtomicUsize,
}

pub fn plain_usage(input: u64, output: u64) -> UsageReport {
    UsageReport {
        input_total: Reported::Count(input),
        cache_read: Reported::Count(0),
        cache_write_total: Reported::Count(0),
        cache_write_by_ttl: None,
        output: Reported::Count(output),
        reasoning: Reported::Count(0),
        server_tool_uses: Reported::Count(0),
    }
}

impl FakeGateway {
    pub fn new(provider: EgressProvider) -> Self {
        Self {
            provider,
            script: Mutex::new(VecDeque::new()),
            seen: Mutex::new(Vec::new()),
            probes: Mutex::new(Vec::new()),
            models: Mutex::new(KeyModels::Unknown),
            listings: AtomicUsize::new(0),
        }
    }

    pub fn refuse_key(&self, key: &str) {
        self.answer_probe(key, KeyProbe::Rejected);
    }

    pub fn answer_probe(&self, key: &str, answer: KeyProbe) {
        self.probes
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push((key.to_owned(), answer));
    }

    pub fn list_models(&self, models: KeyModels) {
        *self
            .models
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = models;
    }

    pub fn listings(&self) -> usize {
        self.listings.load(Ordering::SeqCst)
    }

    pub fn then(&self, answer: FakeAnswer) {
        self.script
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push_back(answer);
    }

    pub fn seen(&self) -> Vec<FakeSeen> {
        self.seen
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }
}

#[async_trait]
impl ModelGateway for FakeGateway {
    fn provider(&self) -> EgressProvider {
        self.provider
    }

    async fn probe(&self, key: &ProviderKey) -> KeyProbe {
        self.probes
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .iter()
            .rev()
            .find(|(each, _)| each == key.expose())
            .map_or(KeyProbe::Accepted, |(_, answer)| *answer)
    }

    async fn models(&self, _: &ProviderKey) -> KeyModels {
        self.listings.fetch_add(1, Ordering::SeqCst);
        tokio::task::yield_now().await;
        self.models
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    async fn forward(
        &self,
        request: UpstreamRequest,
        key: ProviderKey,
        idempotency: RequestId,
    ) -> Result<UpstreamExchange, UpstreamFailure> {
        let mut answer = self
            .script
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .pop_front()
            .unwrap_or(FakeAnswer::Usage(plain_usage(10, 5)));
        while let FakeAnswer::Delayed(wait, inner) = answer {
            nessa_timer::clock::sleep(wait).await;
            answer = *inner;
        }
        let provider_request_id = {
            let mut seen = self
                .seen
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let id = format!("req_fake_{}", seen.len() + 1);
            if !matches!(answer, FakeAnswer::NotSent) {
                seen.push(FakeSeen {
                    idempotency,
                    key: key.expose().to_owned(),
                    path: request.path.clone(),
                    model: request.model.clone(),
                    provider_request_id: id.clone(),
                    headers: request.headers.clone(),
                    body: request.body.clone(),
                });
            }
            id
        };
        let (sender, usage) = oneshot::channel();
        let (status, chunks, report): (
            u16,
            Vec<Result<Bytes, UpstreamFailure>>,
            Option<UpstreamUsage>,
        ) = match answer {
            FakeAnswer::NotSent => return Err(UpstreamFailure::NotSent),
            FakeAnswer::Lost => return Err(UpstreamFailure::Lost),
            FakeAnswer::Usage(report) => (
                200,
                vec![
                    Ok(Bytes::from_static(b"{\"ok\":")),
                    Ok(Bytes::from_static(b"true}")),
                ],
                Some(UpstreamUsage::Reported(report)),
            ),
            FakeAnswer::Cut => (
                200,
                vec![
                    Ok(Bytes::from_static(b"{\"ok\":")),
                    Err(UpstreamFailure::Lost),
                ],
                Some(UpstreamUsage::Missing),
            ),
            FakeAnswer::Status(status) => (
                status,
                vec![Ok(Bytes::from_static(b"{\"error\":{}}"))],
                Some(UpstreamUsage::Missing),
            ),
            FakeAnswer::Delayed(..) => unreachable!("delays are unwrapped above"),
        };
        let mut sender = Some(sender);
        let mut report = report;
        let body = stream::iter(chunks)
            .chain(stream::poll_fn(move |_| {
                if let (Some(sender), Some(report)) = (sender.take(), report.take()) {
                    let _ = sender.send(report);
                }
                std::task::Poll::Ready(None)
            }))
            .boxed();
        Ok(UpstreamExchange {
            status,
            headers: vec![
                ("content-type".into(), "application/json".into()),
                ("request-id".into(), "req_fake".into()),
                ("set-cookie".into(), "session=provider".into()),
                ("anthropic-organization-id".into(), "org_provider".into()),
            ],
            provider_request_id: Some(provider_request_id),
            body,
            usage,
        })
    }
}
