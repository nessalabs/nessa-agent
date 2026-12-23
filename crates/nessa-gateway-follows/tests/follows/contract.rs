use crate::support::{FakeLog, FakeLogHarness, FakePicture};
use nessa_gateway_follows::contract_tests::{log_contract, picture_contract};
use tokio::sync::watch;

#[tokio::test(start_paused = true)]
async fn spec_follow_016_fake_log() {
    for changes in [0, 1, 2, 5] {
        log_contract(&FakeLogHarness(FakeLog::new(changes))).await;
    }
}

#[tokio::test(start_paused = true)]
async fn spec_follow_016_fake_picture() {
    picture_contract(&FakePicture(watch::channel(0).0)).await;
}
