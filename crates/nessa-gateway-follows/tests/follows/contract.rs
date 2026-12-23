use crate::support::{FakeList, FakeLog, FakeLogHarness};
use nessa_gateway_follows::contract_tests::{log_contract, whole_contract};
use tokio::sync::watch;

#[tokio::test(start_paused = true)]
async fn spec_follow_016_fake_log() {
    for changes in [0, 1, 2, 5] {
        log_contract(&FakeLogHarness(FakeLog::new(changes))).await;
    }
}

#[tokio::test(start_paused = true)]
async fn spec_follow_016_fake_whole() {
    whole_contract(&FakeList(watch::channel(Vec::new()).0)).await;
}
