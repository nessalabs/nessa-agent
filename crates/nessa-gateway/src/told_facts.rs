use std::{
    future::Future,
    sync::{Arc, Mutex},
    time::Duration,
};

use nessa_auth::application::ports::Clock;
use nessa_telemetry::{Event, Run, Runs, Shape, Sink, StartedBy, Telemetry};

pub(crate) struct Stopped;
impl Clock for Stopped {
    fn unix_milliseconds(&self) -> u64 {
        1_766_466_000_000
    }
}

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

pub(crate) async fn told_in(work: impl Future<Output = ()>) -> Vec<String> {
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
