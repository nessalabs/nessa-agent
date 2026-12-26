use std::collections::BTreeSet;

use async_trait::async_trait;
use bytes::Bytes;
use futures_util::stream::BoxStream;
use nessa_agent_launch::spec::EgressProvider;

use super::keys::ProviderKey;
use crate::domain::{RequestId, UsageReport};

#[derive(Clone, Debug)]
pub struct UpstreamRequest {
    pub provider: EgressProvider,
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: Bytes,
    pub model: String,
    pub stream: bool,
}

pub struct UpstreamExchange {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub provider_request_id: Option<String>,
    pub body: BoxStream<'static, Result<Bytes, UpstreamFailure>>,
    pub usage: tokio::sync::oneshot::Receiver<UpstreamUsage>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum UpstreamUsage {
    Reported(UsageReport),
    Missing,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UpstreamFailure {
    NotSent,
    Lost,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeyProbe {
    Accepted,
    Rejected,
    Unanswered,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum KeyModels {
    Listed(BTreeSet<String>),
    Unknown,
}

#[async_trait]
pub trait ModelGateway: Send + Sync + 'static {
    fn provider(&self) -> EgressProvider;
    async fn probe(&self, key: &ProviderKey) -> KeyProbe;
    async fn models(&self, key: &ProviderKey) -> KeyModels;
    async fn forward(
        &self,
        request: UpstreamRequest,
        key: ProviderKey,
        idempotency: RequestId,
    ) -> Result<UpstreamExchange, UpstreamFailure>;
}
