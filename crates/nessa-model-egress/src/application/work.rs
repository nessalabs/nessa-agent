use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Notify;

#[derive(Default)]
pub struct Work {
    open: AtomicUsize,
    idle: Notify,
    shutting_down: AtomicBool,
    shutdown: Notify,
}

pub struct Working(Arc<Work>);

impl Work {
    pub fn begin(self: &Arc<Self>) -> Working {
        self.open.fetch_add(1, Ordering::SeqCst);
        Working(Arc::clone(self))
    }

    pub fn open(&self) -> usize {
        self.open.load(Ordering::SeqCst)
    }

    pub fn cancel(&self) {
        self.shutting_down.store(true, Ordering::SeqCst);
        self.shutdown.notify_waiters();
    }

    pub fn is_cancelled(&self) -> bool {
        self.shutting_down.load(Ordering::SeqCst)
    }

    pub async fn cancelled(&self) {
        loop {
            let notified = self.shutdown.notified();
            if self.is_cancelled() {
                return;
            }
            notified.await;
        }
    }

    pub async fn drained(&self, within: Duration) -> bool {
        let wait = async {
            loop {
                let idle = self.idle.notified();
                if self.open() == 0 {
                    return;
                }
                idle.await;
            }
        };
        tokio::select! {
            () = wait => true,
            () = nessa_timer::clock::sleep(within) => self.open() == 0,
        }
    }
}

impl Drop for Working {
    fn drop(&mut self) {
        if self.0.open.fetch_sub(1, Ordering::SeqCst) == 1 {
            self.0.idle.notify_waiters();
        }
    }
}

#[cfg(test)]
mod settle_tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    use async_trait::async_trait;
    use nessa_agent_launch::protocol::{OriginKind, Payer};
    use nessa_agent_launch::spec::EgressProvider;

    use super::Work;
    use crate::application::proxy::Settle;
    use crate::application::store::{
        AccountsAt, AdmitRequest, Attribution, EgressStore, EgressStoreError, Held, RowPage,
        RowQuery, UsageRead,
    };
    use crate::domain::{Admission, CostMicros, LedgerOutcome, LedgerRow, RequestId, RunRef};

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
}
