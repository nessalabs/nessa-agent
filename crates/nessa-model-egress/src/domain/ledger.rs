use nessa_agent_launch::protocol::{OriginKind, Payer};
use nessa_agent_launch::spec::EgressProvider;
use nessa_deployment_core::{Epoch, StoreIncarnation};

use super::budget::CostMicros;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct RequestId([u8; 16]);

impl RequestId {
    pub fn v7(unix_ms: u64, random: [u8; 10]) -> Self {
        let mut bytes = [0u8; 16];
        bytes[..6].copy_from_slice(&unix_ms.to_be_bytes()[2..]);
        bytes[6..].copy_from_slice(&random);
        bytes[6] = 0x70 | (bytes[6] & 0x0f);
        bytes[8] = 0x80 | (bytes[8] & 0x3f);
        Self(bytes)
    }

    pub fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }

    pub fn parse(text: &str) -> Option<Self> {
        StoreIncarnation::parse(text)
            .ok()
            .map(|parsed| Self(*parsed.as_bytes()))
    }
}

impl std::fmt::Display for RequestId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        StoreIncarnation::from_bytes(self.0).fmt(formatter)
    }
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct RunRef {
    pub store: StoreIncarnation,
    pub conversation: String,
    pub turn: String,
    pub run_epoch: Epoch,
}

pub use nessa_egress_core::usage::{
    CacheRequest, CacheTtl, InputBucket, LedgerOutcome, Reported, TokenUsage, Usage, UsageReport,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LedgerRow {
    pub request_id: RequestId,
    pub run: RunRef,
    pub provider_request_id: Option<String>,
    pub organization: String,
    pub owning_group: String,
    pub initiator: String,
    pub origin_kind: OriginKind,
    pub payer: Payer,
    pub provider: EgressProvider,
    pub model: String,
    pub usage: Option<TokenUsage>,
    pub cost: CostMicros,
    pub reserved: CostMicros,
    pub price_version: String,
    pub outcome: LedgerOutcome,
    pub admitted_at_ms: u64,
    pub settled_at_ms: Option<u64>,
}
