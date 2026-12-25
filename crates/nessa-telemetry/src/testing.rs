use crate::{Event, Run, Runs, Shape, Sink, StartedBy, Telemetry, Value};
use std::{
    future::Future,
    sync::{Arc, Mutex, OnceLock},
    time::Duration,
};

/// Keeps what is told to it.
#[derive(Clone, Default)]
pub struct Told {
    kept: Kept,
    telemetry: Telemetry,
}

#[derive(Clone)]
struct One {
    run: String,
    by: &'static str,
    line: String,
}

type Kept = Arc<Mutex<Vec<One>>>;

struct Keeping(Kept);
impl Sink for Keeping {
    fn emit(&self, event: &Event) {
        if let Shape::Raised { run, by } = event.shape() {
            let mut line = event.name().to_owned();
            for (key, value) in event.attributes().iter() {
                match value {
                    Value::Text(value) => line.push_str(&format!(" {key}={value}")),
                    Value::Int(value) => line.push_str(&format!(" {key}={value}")),
                    Value::Float(_) | Value::Bool(_) => panic!("{key} is no text or number"),
                }
            }
            let (run, by) = (run.as_str().to_owned(), by.name());
            self.0.lock().unwrap().push(One { run, by, line });
        }
    }
}

static PROCESS: OnceLock<Told> = OnceLock::new();

impl Told {
    /// What is told by work that has no run of a test's own.
    pub fn of_process() -> &'static Self {
        PROCESS.get_or_init(|| {
            let told = Self::new();
            told.runs().serve_process();
            told
        })
    }

    /// The run, and the fact, of each whose line has `part` in it.
    pub fn about(&self, part: &str) -> Vec<(String, String)> {
        let kept = self.all().into_iter();
        kept.filter(|one| one.line.contains(part))
            .map(|one| (one.run, one.line))
            .collect()
    }

    /// The name of the request or the work, and the fact, of each whose line has
    /// `part` in it.
    pub fn works(&self, part: &str) -> Vec<(&'static str, String)> {
        let kept = self.all().into_iter();
        kept.filter(|one| one.line.contains(part))
            .map(|one| (one.by, one.line))
            .collect()
    }

    fn all(&self) -> Vec<One> {
        assert!(self.telemetry.flush(Duration::from_secs(10)));
        self.kept.lock().unwrap().clone()
    }

    /// Told nothing yet.
    pub fn new() -> Self {
        let kept = Arc::default();
        let telemetry = Telemetry::new(vec![Box::new(Keeping(Arc::clone(&kept)))], 4096).unwrap();
        Self { kept, telemetry }
    }

    /// Begins runs that tell this.
    pub fn runs(&self) -> Runs {
        Runs::new(self.telemetry.clone())
    }

    /// A run that tells this.
    pub fn begin(&self) -> Run {
        self.runs().begin(None, StartedBy::Request("test"))
    }

    /// What was told in `run`.
    pub fn in_run(&self, run: &Run) -> Vec<String> {
        let kept = self.all().into_iter();
        kept.filter(|one| one.run == run.id().as_str())
            .map(|one| one.line)
            .collect()
    }
}

/// What `work` told, each fact with its details, all of it in the run it was done
/// in.
pub async fn told_lines_in(work: impl Future<Output = ()>) -> Vec<String> {
    let told = Told::new();
    let run = told.begin();
    run.carry(work).await;
    told.in_run(&run)
}

/// Do `work` in a run of its own and return the names of the facts it told.
pub async fn told_in(work: impl Future<Output = ()>) -> Vec<String> {
    let told = Told::new();
    let run = told.begin();
    run.carry(work).await;
    let all = told.about("");
    assert!(all.iter().all(|(of, _)| of == run.id().as_str()));
    let names = all.iter().filter_map(|(_, line)| line.split(' ').next());
    names.map(str::to_owned).collect()
}
