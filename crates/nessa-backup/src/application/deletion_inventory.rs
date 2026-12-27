use std::collections::HashSet;

use super::super::domain::{DeletionFence, DeletionLog, FenceKind};
use super::ports::{
    DeletionLogStore, FenceSource, InventoryCapturePolicyEvaluator, InventoryDecision,
    InventoryDecisionAudit, InventoryDenial, InventoryFacts, LogStoreError,
};

const REPLACE_ATTEMPTS: u32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InventoryFailure {
    Unreadable,
    NotStored,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CaptureError {
    Denied(InventoryDenial),
    NotAudited,
    Inventory(InventoryFailure),
}

pub async fn capture_inventory(
    facts: &InventoryFacts<'_>,
    policy: &dyn InventoryCapturePolicyEvaluator,
    audit: &dyn InventoryDecisionAudit,
    fences: &[&dyn FenceSource],
    store: &dyn DeletionLogStore,
) -> Result<DeletionLog, CaptureError> {
    let decision = policy.evaluate(facts);
    if audit.record(facts, &decision).is_err() {
        return Err(CaptureError::NotAudited);
    }
    match decision {
        InventoryDecision::Allow { .. } => capture_fences(fences, store)
            .await
            .map_err(CaptureError::Inventory),
        InventoryDecision::Deny(reason) => {
            tracing::warn!(
                ?reason,
                kind = facts.kind,
                cause = facts.cause.as_str(),
                action = facts.action.as_str(),
                "the deletion inventory was not written"
            );
            Err(CaptureError::Denied(reason))
        }
    }
}

pub async fn capture_fences(
    fences: &[&dyn FenceSource],
    store: &dyn DeletionLogStore,
) -> Result<DeletionLog, InventoryFailure> {
    let _lease = store
        .hold_reconciliation()
        .await
        .map_err(|()| InventoryFailure::NotStored)?;
    for _ in 0..REPLACE_ATTEMPTS {
        let loaded = store
            .load()
            .await
            .map_err(|()| InventoryFailure::Unreadable)?;
        let mut pending = Vec::new();
        for source in fences {
            match source.fences().await {
                Ok(found) => pending.extend(found),
                Err(()) => return Err(InventoryFailure::Unreadable),
            }
        }
        let next = reconcile(&loaded, pending);
        if next.canonical() == loaded.canonical() {
            return Ok(loaded);
        }
        match store.store(&loaded, &next).await {
            Ok(()) => return Ok(next),
            Err(LogStoreError::Stale) => continue,
            Err(LogStoreError::Failed) => return Err(InventoryFailure::NotStored),
        }
    }
    Err(InventoryFailure::NotStored)
}

fn reconcile(loaded: &DeletionLog, fences: Vec<DeletionFence>) -> DeletionLog {
    let live_grants: HashSet<&str> = fences
        .iter()
        .filter(|fence| is_share_grant(fence))
        .map(|fence| fence.key())
        .collect();
    let mut kept = Vec::new();
    for entry in loaded.entries() {
        if is_share_grant(entry.fence()) && !live_grants.contains(entry.fence().key()) {
            continue;
        }
        kept.push(entry.fence().clone());
    }
    let mut log = DeletionLog::default();
    for fence in kept.into_iter().chain(fences) {
        let (next, _append) = log.append(fence);
        log = next;
    }
    log
}

fn is_share_grant(fence: &DeletionFence) -> bool {
    matches!(fence.kind(), FenceKind::ShareGrant { .. })
}
