use super::{
    budgets::MAX_WIRE_INTEGER,
    socket::{failure, success},
    state::ProductRouteState,
};
use crate::nessa_cloud::usage::UsageRefusal;
use nessa_cloud_contract::{AccountUsage, FeatureState, Plan, UsedAmount};
use nessa_protocol::product::generated::{
    CloudUsage, CloudUsageAmount, CloudUsageErrorCode, NessaCloudTier,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use serde_json::json;

pub(super) async fn dispatch(state: &ProductRouteState, frame: RequestFrame) -> OutgoingMessage {
    let refused = |code: CloudUsageErrorCode| failure(&frame.id, code.as_str());
    if frame.params != json!({}) {
        return refused(CloudUsageErrorCode::InvalidRequest);
    }
    let Some(reader) = state.accounts.nessa_cloud_usage.as_ref() else {
        return refused(CloudUsageErrorCode::NessaCloudNotConfigured);
    };
    match reader.read().await {
        Ok(usage) => match to_wire(usage) {
            Some(usage) => success(&frame.id, &usage),
            None => refused(CloudUsageErrorCode::NessaCloudUpstreamUnavailable),
        },
        Err(UsageRefusal::VaultLocked) => refused(CloudUsageErrorCode::VaultLocked),
        Err(UsageRefusal::NotConnected) => refused(CloudUsageErrorCode::NessaCloudNotConnected),
        Err(UsageRefusal::Unavailable) => {
            refused(CloudUsageErrorCode::NessaCloudUpstreamUnavailable)
        }
    }
}

fn to_wire(usage: AccountUsage) -> Option<CloudUsage> {
    let AccountUsage {
        account,
        plan,
        limits,
        features,
        used,
        read_at_ms,
        ..
    } = usage;
    Some(CloudUsage {
        account,
        tier: match plan {
            Plan::Free => NessaCloudTier::Free,
            Plan::Pro => NessaCloudTier::Pro,
            Plan::Max => NessaCloudTier::Max,
            Plan::Custom => NessaCloudTier::Custom,
        },
        publishing: match features.publishing {
            FeatureState::On => "allowed",
            FeatureState::PausedForAccount | FeatureState::PausedForEveryone => "paused",
        }
        .into(),
        pages: amount(&used.published_pages, limits.published_pages)?,
        live_seconds: amount(&used.live_seconds_per_month, limits.live_seconds_per_month)?,
        copied_bytes: amount(&used.copy_bytes, limits.copy_bytes)?,
        publishes_today: amount(&used.publishes_per_day, limits.publishes_per_day)?,
        live_bytes: carried(limits.live_bytes)?,
        page_bytes: carried(limits.page_bytes)?,
        read_at: carried(read_at_ms)?,
    })
}

fn amount(used: &UsedAmount, limit: u64) -> Option<CloudUsageAmount> {
    Some(CloudUsageAmount {
        used: carried(used.used)?,
        limit: Some(carried(limit)?),
    })
}

fn carried(number: u64) -> Option<u64> {
    (number <= MAX_WIRE_INTEGER).then_some(number)
}
