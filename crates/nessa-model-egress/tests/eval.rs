use std::fs;
use std::path::Path;
use std::time::Duration;

use nessa_model_egress::application::UsageRead;
use nessa_model_egress::infrastructure::{Ledger, SCHEMA};
use nessa_timer::clock::os;

fn warp_wall(folder: &Path, ahead: Duration) {
    let ms = ahead.as_millis();
    fs::write(
        folder.join("clock.jsonl"),
        format!("{{\"seq\":1,\"kind\":\"wall\",\"byMs\":{ms},\"monoMs\":{ms},\"wallMs\":{ms}}}\n"),
    )
    .unwrap();
    let seen = folder.join("seen").join("gateway.json");
    let started = os::now();
    while !fs::read_to_string(&seen).is_ok_and(|ack| ack.contains("\"clock\":1")) {
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "the warp was never applied"
        );
        os::sleep(Duration::from_millis(5));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_sqlite_ledger_keeps_the_process_clock() {
    let control = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let _running = nessa_eval_control::start(control.path(), "gateway").unwrap();
    let path = data.path().join("egress").join("ledger.sqlite");
    nessa_local_storage::create_directory(path.parent().unwrap()).unwrap();
    let ledger = Ledger::over(
        nessa_data::SqlStore::sqlite(&path, SCHEMA, nessa_deployment_core::Epoch::FIRST).unwrap(),
    );
    let ahead = Duration::from_secs(40 * 24 * 60 * 60);
    let before = ledger.accounts().await.unwrap().now_ms;
    warp_wall(control.path(), ahead);
    let after = ledger.accounts().await.unwrap().now_ms;
    assert!(after - before >= u64::try_from(ahead.as_millis()).unwrap());
}
