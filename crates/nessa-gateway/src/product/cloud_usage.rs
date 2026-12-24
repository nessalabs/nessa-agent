use super::{
    socket::{failure, success},
    state::ProductRouteState,
};
use crate::nessa_cloud::usage::UsageRefusal;
use nessa_cloud_contract::{Account, Plan};
use nessa_contract_cloud::shapes::{
    CloudUsage, CloudUsageAmount, CloudUsageErrorCode, NessaCloudTier,
};
use nessa_product_values::wire_bounds::MAX_WIRE_INTEGER;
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
        Ok(account) => match to_wire(account) {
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

fn to_wire(account: Account) -> Option<CloudUsage> {
    let Account {
        account,
        username,
        needs_username,
        plan,
        tier,
        guards,
        used,
        on,
        read_at_ms,
        ..
    } = account;
    Some(CloudUsage {
        account,
        username,
        needs_username,
        tier: match plan {
            Plan::Free => NessaCloudTier::Free,
            Plan::Pro => NessaCloudTier::Pro,
            Plan::Max => NessaCloudTier::Max,
            Plan::Custom => NessaCloudTier::Custom,
        },
        publishing: if on.publishing { "allowed" } else { "paused" }.into(),
        pages: amount(used.pages, tier.pages)?,
        live_seconds: amount(used.live_seconds_this_month, guards.live_seconds_per_month)?,
        stored_bytes: amount(used.stored_bytes, tier.stored_bytes)?,
        publishes_today: amount(used.publishes_today, guards.publishes_per_day)?,
        live_bytes: carried(guards.live_bytes)?,
        page_bytes: carried(guards.page_bytes)?,
        read_at: carried(read_at_ms)?,
    })
}

fn amount(used: u64, limit: u64) -> Option<CloudUsageAmount> {
    Some(CloudUsageAmount {
        used: carried(used)?,
        limit: Some(carried(limit)?),
    })
}

fn carried(number: u64) -> Option<u64> {
    (number <= MAX_WIRE_INTEGER).then_some(number)
}
