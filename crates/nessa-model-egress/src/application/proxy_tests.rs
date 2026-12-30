use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use nessa_agent_launch::protocol::{OriginKind, Payer};

use super::*;
use crate::application::store::{AccountsAt, Held, RowPage, RowQuery, UsageRead};
use crate::domain::{LedgerRow, RunRef};

struct UnavailableStore {
    settle_calls: AtomicUsize,
}

#[async_trait]
impl UsageRead for UnavailableStore {
    async fn rows(&self, _: &RowQuery) -> Result<RowPage, EgressStoreError> {
        Err(EgressStoreError::Unavailable("down".into()))
    }
    async fn accounts(&self) -> Result<AccountsAt, EgressStoreError> {
        Err(EgressStoreError::Unavailable("down".into()))
    }
    async fn spend(&self) -> Result<AccountsAt, EgressStoreError> {
        Err(EgressStoreError::Unavailable("down".into()))
    }
}

#[async_trait]
impl EgressStore for UnavailableStore {
    async fn admit(&self, _: &AdmitRequest) -> Result<Admission, EgressStoreError> {
        Err(EgressStoreError::Unavailable("down".into()))
    }
    async fn settle(&self, _: &LedgerRow) -> Result<(), EgressStoreError> {
        self.settle_calls.fetch_add(1, Ordering::SeqCst);
        Err(EgressStoreError::Unavailable("down".into()))
    }
    async fn hold(&self, _: u64) -> Result<Held, EgressStoreError> {
        Err(EgressStoreError::Unavailable("down".into()))
    }
    async fn revoked(&self, _: &RunRef) -> Result<bool, EgressStoreError> {
        Err(EgressStoreError::Unavailable("down".into()))
    }
    async fn reconcile(&self) -> Result<u64, EgressStoreError> {
        Err(EgressStoreError::Unavailable("down".into()))
    }
}

#[tokio::test]
async fn settle_write_exits_promptly_when_work_is_cancelled() {
    let work = Arc::new(Work::default());
    let store = Arc::new(UnavailableStore {
        settle_calls: AtomicUsize::new(0),
    });
    let settle = Settle {
        work: Arc::clone(&work),
        store: store.clone(),
        attribution: Attribution {
            organization: "org".into(),
            owning_group: "grp".into(),
            initiator: "usr".into(),
            origin_kind: OriginKind::Person,
            payer: Payer {
                kind: nessa_agent_launch::protocol::PayerKind::Team,
                group: "grp".into(),
                fallback: false,
            },
            provider: EgressProvider::Anthropic,
            model: "m".into(),
            price_version: "v1".into(),
        },
        run: RunRef {
            store: nessa_deployment_core::StoreIncarnation::from_bytes([1; 16]),
            conversation: "c1".into(),
            turn: "t1".into(),
            run_epoch: nessa_deployment_core::Epoch::new(1).unwrap(),
        },
        request_id: RequestId::from_bytes([2; 16]),
    };
    settle.refused(LedgerOutcome::ProviderRefused, CostMicros::new(10).unwrap());
    tokio::time::sleep(Duration::from_millis(30)).await;
    work.cancel();
    assert!(work.drained(Duration::from_millis(500)).await);
    assert!(store.settle_calls.load(Ordering::SeqCst) >= 1);
}
