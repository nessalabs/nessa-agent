use super::LiveDocs;
use nessa_timer::clock;
use std::sync::Arc;
use std::time::Duration;

pub const TEND_EVERY: Duration = Duration::from_secs(5);
pub const LOOK_AGAIN_EVERY: Duration = Duration::from_secs(60);

pub async fn keep_tended(docs: Arc<LiveDocs>) {
    let mut recovered = docs.recover().await.is_ok();
    let mut looked = clock::now();
    loop {
        clock::sleep(TEND_EVERY).await;
        docs.tick().await;
        if clock::now().duration_since(looked) < LOOK_AGAIN_EVERY {
            continue;
        }
        looked = clock::now();
        docs.access_changed(None, None).await;
        if !recovered {
            recovered = docs.recover().await.is_ok();
        }
    }
}
