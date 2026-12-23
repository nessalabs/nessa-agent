use nessa_telemetry::{Event, Run, Runs, Shape, Sink, StartedBy, Telemetry, Value};
use std::{
    future::Future,
    sync::{Arc, Mutex, OnceLock},
    time::Duration,
};

#[derive(Clone, Default)]
pub(crate) struct Told {
    kept: Arc<Mutex<Vec<(String, String)>>>,
    telemetry: Telemetry,
}

struct Keeping(Arc<Mutex<Vec<(String, String)>>>);
impl Sink for Keeping {
    fn emit(&self, event: &Event) {
        if let Shape::Raised { run, .. } = event.shape() {
            let mut line = event.name().to_owned();
            for (key, value) in event.attributes().iter() {
                let Value::Text(value) = value else {
                    panic!("{key} is no text");
                };
                line.push_str(&format!(" {key}={value}"));
            }
            self.0.lock().unwrap().push((run.as_str().to_owned(), line));
        }
    }
}

static PROCESS: OnceLock<Told> = OnceLock::new();

impl Told {
    pub(crate) fn of_process() -> &'static Self {
        PROCESS.get_or_init(|| {
            let told = Self::new();
            Runs::new(told.telemetry.clone()).serve_process();
            told
        })
    }

    pub(crate) fn about(&self, part: &str) -> Vec<(String, String)> {
        assert!(self.telemetry.flush(Duration::from_secs(10)));
        let mut kept = self.kept.lock().unwrap().clone();
        kept.retain(|(_, line)| line.contains(part));
        kept
    }

    pub(crate) fn new() -> Self {
        let kept = Arc::default();
        let telemetry = Telemetry::new(vec![Box::new(Keeping(Arc::clone(&kept)))], 4096).unwrap();
        Self { kept, telemetry }
    }

    pub(crate) fn begin(&self) -> Run {
        Runs::new(self.telemetry.clone()).begin(None, StartedBy::Request("test"))
    }

    pub(crate) fn in_run(&self, run: &Run) -> Vec<String> {
        assert!(self.telemetry.flush(Duration::from_secs(10)));
        let kept = self.kept.lock().unwrap();
        kept.iter()
            .filter(|(of, _)| of == run.id().as_str())
            .map(|(_, line)| line.clone())
            .collect()
    }
}

pub(crate) async fn told_in(work: impl Future<Output = ()>) -> Vec<String> {
    let told = Told::new();
    let run = told.begin();
    run.carry(work).await;
    told.in_run(&run)
}
