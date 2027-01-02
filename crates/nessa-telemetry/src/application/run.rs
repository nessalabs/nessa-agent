//! One run: a piece of work with an id, from what started it to its end.
//!
//! ```text
//! Runs::begin ──▶ Run ──carry(work)──▶ raise(Fact)        ──▶ Telemetry
//!                                  ├─▶ pass("step")       ──▶ the run's trail
//!                                  └─▶ raise_failed(..)   ──▶ Telemetry, with the trail
//! ```
//!
//! The work finds its run by itself ([`Run::here`]), so no function passes one
//! on. A spawned task has no run until [`spawn`] or [`Run::carry`] gives it one, and
//! a blocking one until [`blocking`] or [`Run::within`] does. Whoever
//! begins runs is given its [`Runs`]. Only what nobody can hand anything to, an
//! error line, a panic and work without a run, raises through what
//! [`Runs::serve_process`] set.
use super::Telemetry;
use crate::domain::{Event, Fact, Failure, RunId, Shape, StartedBy, Step, Trail};
use nessa_timer::clock;
use std::{
    borrow::Cow,
    future::Future,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, PoisonError, RwLock,
    },
    time::{Duration, Instant},
};

tokio::task_local! {
    static RUN: Run;
    static BACKGROUND: &'static str;
}

/// Shorter than every limit a caller puts around a call.
const LONG_WAIT: Duration = Duration::from_secs(2);

static PROCESS: RwLock<Option<Runs>> = RwLock::new(None);

/// Begins runs that tell one [`Telemetry`].
#[derive(Clone, Debug, Default)]
pub struct Runs {
    telemetry: Telemetry,
}

impl Runs {
    /// Runs that tell `telemetry`.
    pub fn new(telemetry: Telemetry) -> Self {
        Self { telemetry }
    }

    /// Have every run of this process that nobody else began tell these. The
    /// first call counts until [`Self::shutdown_process`] releases it.
    pub fn serve_process(self) {
        let mut slot = PROCESS.write().unwrap_or_else(PoisonError::into_inner);
        if slot.is_none() {
            *slot = Some(self);
        }
    }

    /// Release the process-wide [`Runs`] clone and flush/shut down its [`Telemetry`].
    pub fn shutdown_process(wait: Duration) -> bool {
        let runs = PROCESS
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        runs.is_none_or(|runs| runs.telemetry.shutdown(wait))
    }

    /// The runs of this process, told to nobody until [`Self::serve_process`].
    fn of_process() -> Self {
        PROCESS
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .unwrap_or_default()
    }

    /// Begin a run. `id` is the one it was asked for with, if any.
    pub fn begin(&self, id: Option<RunId>, by: StartedBy) -> Run {
        Run(Arc::new(Inner {
            id: id.unwrap_or_else(new_id),
            by,
            began: clock::os::now(),
            trail: Mutex::default(),
            failed: AtomicBool::new(false),
            telemetry: self.telemetry.clone(),
        }))
    }
}

fn new_id() -> RunId {
    let mut random = [0; 12];
    if getrandom::fill(&mut random).is_err() {
        random = [0; 12];
    }
    RunId::from_random(random)
}

/// One run. Cheap to clone; every clone is the same run.
#[derive(Clone, Debug)]
pub struct Run(Arc<Inner>);

#[derive(Debug)]
struct Inner {
    id: RunId,
    by: StartedBy,
    began: Instant,
    trail: Mutex<Trail>,
    failed: AtomicBool,
    telemetry: Telemetry,
}

impl Run {
    /// The run this work is part of, if it has one.
    pub fn current() -> Option<Self> {
        RUN.try_with(Clone::clone).ok()
    }

    /// The run this work is part of, or one of its own.
    pub fn here() -> Self {
        Self::current().unwrap_or_else(|| Self::of_work(background_name().unwrap_or("background")))
    }

    /// A new run of work that nobody waits for: `name` says which.
    pub fn of_work(name: &'static str) -> Self {
        Runs::of_process().begin(None, StartedBy::Work(name))
    }

    /// Do `work` as part of this run.
    pub fn carry<Work: Future>(&self, work: Work) -> impl Future<Output = Work::Output> {
        RUN.scope(self.clone(), work)
    }

    /// Do `work`, which waits for nothing, as part of this run.
    pub fn within<Out>(&self, work: impl FnOnce() -> Out) -> Out {
        RUN.sync_scope(self.clone(), work)
    }

    /// Its id.
    pub fn id(&self) -> RunId {
        self.0.id
    }

    /// Who or what started it.
    pub fn started_by(&self) -> StartedBy {
        self.0.by
    }

    /// Whether a failure of it was told.
    pub fn has_failed(&self) -> bool {
        self.0.failed.load(Ordering::Relaxed)
    }

    /// Note that it went through `step`. Told only if the run fails.
    pub fn pass(&self, step: impl Into<Cow<'static, str>>) {
        self.trail().push(Step {
            name: step.into(),
            after: self.age(),
        });
    }

    /// Tell that `fact` happened.
    pub fn raise(&self, fact: Fact) {
        self.pass(fact.name);
        let shape = Shape::Raised {
            run: self.0.id,
            by: self.0.by,
        };
        self.0
            .telemetry
            .emit(Event::new(fact.name, shape, clock::wall_now()).with(fact.details));
    }

    /// Tell that it failed, with what it went through before.
    pub fn raise_failed(&self, failure: Failure, took: Option<Duration>) {
        self.0.failed.store(true, Ordering::Relaxed);
        let shape = Shape::Failed {
            run: self.0.id,
            by: self.0.by,
            failure,
            took,
            before: self.trail().clone(),
        };
        self.0
            .telemetry
            .emit(Event::new("failed", shape, clock::wall_now()));
    }

    /// How long ago it began.
    pub fn age(&self) -> Duration {
        clock::os::now().saturating_duration_since(self.0.began)
    }

    fn trail(&self) -> std::sync::MutexGuard<'_, Trail> {
        self.0.trail.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Do `work`, which goes on for long and which nobody waits for. What it does
/// outside a run gets one of its own each time, called `name`.
pub fn background<Work: Future>(
    name: &'static str,
    work: Work,
) -> impl Future<Output = Work::Output> {
    BACKGROUND.scope(name, work)
}

fn background_name() -> Option<&'static str> {
    BACKGROUND.try_with(|name| *name).ok()
}

/// Do `work` in a task of its own, as part of the run it is asked in.
pub fn spawn<Work>(work: Work) -> tokio::task::JoinHandle<Work::Output>
where
    Work: Future<Output: Send + 'static> + Send + 'static,
{
    match Held::now().0 {
        Belongs::To(run) => tokio::spawn(run.carry(work)),
        Belongs::Background(name) => tokio::spawn(background(name, work)),
        Belongs::Nowhere => tokio::spawn(work),
    }
}

/// Do `work`, which blocks, off the async threads and as part of the run it is
/// asked in.
pub fn blocking<Out: Send + 'static>(
    work: impl FnOnce() -> Out + Send + 'static,
) -> tokio::task::JoinHandle<Out> {
    let held = Held::now();
    tokio::task::spawn_blocking(move || held.within(work))
}

/// What a task belongs to: its run, else the name of its background work, else
/// nothing. For whoever starts tasks for others and can't use [`spawn`].
#[derive(Clone, Debug)]
pub struct Held(Belongs);

#[derive(Clone, Debug)]
enum Belongs {
    To(Run),
    Background(&'static str),
    Nowhere,
}

impl Held {
    /// What the task that asks belongs to.
    pub fn now() -> Self {
        Self(match (Run::current(), background_name()) {
            (Some(run), _) => Belongs::To(run),
            (None, Some(name)) => Belongs::Background(name),
            (None, None) => Belongs::Nowhere,
        })
    }

    /// Do `work`, which waits for nothing, as part of it.
    pub fn within<Out>(&self, work: impl FnOnce() -> Out) -> Out {
        match &self.0 {
            Belongs::To(run) => run.within(work),
            Belongs::Background(name) => BACKGROUND.sync_scope(name, work),
            Belongs::Nowhere => work(),
        }
    }
}

/// One call to a service outside this computer, as part of the run it is made
/// in. Dropped while it waits for the service, it was given up on: a failure too
/// when it had waited long, else only work that was no longer wanted. It fails
/// once at most.
#[derive(Debug)]
pub struct OutsideCall {
    run: Run,
    service: &'static str,
    verb: String,
    path: Vec<String>,
    began: Instant,
    waiting: Mutex<Option<Instant>>,
    told: AtomicBool,
}

impl OutsideCall {
    /// `verb` to `path` of `service` is about to be sent.
    pub fn begin(service: &'static str, verb: &str, path: &[&str]) -> Self {
        let run = Run::here();
        run.pass(format!("{service} {}", crate::domain::route(verb, path)));
        Self {
            run,
            service,
            verb: verb.to_owned(),
            path: path.iter().map(|part| (*part).to_owned()).collect(),
            began: clock::os::now(),
            waiting: Mutex::new(Some(clock::os::now())),
            told: AtomicBool::new(false),
        }
    }

    /// The value of [`RUN_HEADER`](crate::RUN_HEADER) to send with it.
    pub fn run_id(&self) -> String {
        self.run.id().to_string()
    }

    /// It brought no usable answer: `problem` says why.
    pub fn failed(&self, problem: &'static str) {
        self.waits(false);
        self.tell(problem, None);
    }

    /// It was answered with `status`. An answer that is the service's own
    /// fault is a failure; a refusal is not.
    pub fn answered(&self, status: u16) {
        self.waits(false);
        if status >= 500 {
            self.tell("service_failed", Some(status));
        }
    }

    /// Whether it waits for the service now.
    pub fn waits(&self, waiting: bool) {
        *self.waiting() = waiting.then(clock::os::now);
    }

    fn waiting(&self) -> std::sync::MutexGuard<'_, Option<Instant>> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn tell(&self, problem: &'static str, status: Option<u16>) {
        if self.told.swap(true, Ordering::Relaxed) {
            return;
        }
        let path: Vec<&str> = self.path.iter().map(String::as_str).collect();
        let mut failure = Failure::of_call(self.service, &self.verb, &path, problem);
        if let Some(status) = status {
            failure = failure.status(status);
        }
        let took = clock::os::now().saturating_duration_since(self.began);
        self.run.raise_failed(failure, Some(took));
    }
}

impl Drop for OutsideCall {
    fn drop(&mut self) {
        let since = *self.waiting();
        let waited = since.map(|since| clock::os::now().saturating_duration_since(since));
        if waited.is_some_and(|waited| waited >= LONG_WAIT) {
            self.tell("given_up", None);
        }
    }
}
