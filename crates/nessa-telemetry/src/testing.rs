//! What a test asks of telemetry (feature `test-support`).

use std::{
    future::Future,
    sync::{Arc, Mutex},
    time::Duration,
};

use crate::{Event, Run, Runs, Shape, Sink, StartedBy, Telemetry};

#[derive(Clone, Default)]
struct Kept(Arc<Mutex<Vec<(String, String)>>>);
impl Sink for Kept {
    fn emit(&self, event: &Event) {
        if let Shape::Raised { run, .. } = event.shape() {
            let told = (run.as_str().to_owned(), event.name().to_owned());
            self.0.lock().unwrap().push(told);
        }
    }
}

/// The names of the facts `work` told, each checked to be in the run it was carried in.
pub async fn told_in(work: impl Future<Output = ()>) -> Vec<String> {
    let kept = Kept::default();
    let telemetry = Telemetry::new(vec![Box::new(kept.clone())], 64).unwrap();
    let run: Run = Runs::new(telemetry.clone()).begin(None, StartedBy::Request("test"));
    run.carry(work).await;
    assert!(telemetry.flush(Duration::from_secs(10)));
    let told = kept.0.lock().unwrap().clone();
    told.into_iter()
        .map(|(of, name)| {
            assert_eq!(of, run.id().as_str());
            name
        })
        .collect()
}
