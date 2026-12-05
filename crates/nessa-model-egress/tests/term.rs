use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use nessa_model_egress::application::contract_tests::term::{epoch_view_suite, TermUnderTest};
use nessa_model_egress::application::EpochError;
use nessa_model_egress::infrastructure::route_term::{CachedTerm, TermRead};

#[tokio::test]
async fn cached_term_holds_the_contract() {
    epoch_view_suite(|| {
        let row = Arc::new(Mutex::new(Err(EpochError::Unavailable("unset".into()))));
        let read: TermRead = {
            let row = Arc::clone(&row);
            Arc::new(move || {
                let value = row.lock().unwrap().clone();
                Box::pin(async move { value })
            })
        };
        let (wake, wakes) = mpsc::channel();
        TermUnderTest {
            view: Arc::new(CachedTerm::new(
                read,
                Duration::from_secs(3600),
                Some(wakes),
            )),
            row,
            wake,
        }
    })
    .await;
}
