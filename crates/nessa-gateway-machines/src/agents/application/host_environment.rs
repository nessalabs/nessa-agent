use super::login_shell::{CaptureCancel, CaptureRequest, LoginShell, ShellError, ShellReport};
use nessa_types::agents::launch::ShellVariableRole;
use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use tokio::sync::watch;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CaptureGeneration(u64);

impl CaptureGeneration {
    pub const FIRST: Self = Self(1);

    pub fn next(self) -> Self {
        Self(self.0 + 1)
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct CapturedEnvironment {
    search_path: Vec<PathBuf>,
    selectors: BTreeMap<String, String>,
    plumbing: BTreeMap<String, String>,
    credential_names: Vec<String>,
}

impl CapturedEnvironment {
    pub fn new(
        search_path: Vec<PathBuf>,
        selectors: BTreeMap<String, String>,
        plumbing: BTreeMap<String, String>,
        credential_names: Vec<String>,
    ) -> Self {
        Self {
            search_path,
            selectors,
            plumbing,
            credential_names,
        }
    }

    pub fn search_path(&self) -> &[PathBuf] {
        &self.search_path
    }

    pub fn selectors(&self) -> &BTreeMap<String, String> {
        &self.selectors
    }

    pub fn plumbing(&self) -> &BTreeMap<String, String> {
        &self.plumbing
    }

    pub fn credential_names(&self) -> &[String] {
        &self.credential_names
    }
}

pub fn launch_search_path(capture: &Capture, process: &[PathBuf]) -> Vec<PathBuf> {
    let mut entries = match &capture.state {
        CaptureState::Ready(environment) => environment.search_path().to_vec(),
        CaptureState::InFlight | CaptureState::Failed(_) => Vec::new(),
    };
    for entry in process {
        if entry.is_absolute() && !entries.contains(entry) {
            entries.push(entry.clone());
        }
    }
    entries
}

impl fmt::Debug for CapturedEnvironment {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CapturedEnvironment")
            .field("search_path_entries", &self.search_path.len())
            .field("selectors", &self.selectors.keys().collect::<Vec<_>>())
            .field("plumbing", &self.plumbing.keys().collect::<Vec<_>>())
            .field("credential_names", &self.credential_names)
            .finish()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureFailure {
    NotStarted,
    TimedOut,
    TooMuchOutput,
    ShellFailed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CaptureState {
    InFlight,
    Ready(Arc<CapturedEnvironment>),
    Failed(CaptureFailure),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Capture {
    pub generation: CaptureGeneration,
    pub state: CaptureState,
}

pub trait HostEnvironment: Send + Sync {
    fn current(&self) -> Capture;
    fn recapture(&self) -> CaptureGeneration;
    fn changes(&self) -> watch::Receiver<CaptureGeneration>;
}

pub struct UncapturedEnvironment {
    changes: watch::Sender<CaptureGeneration>,
}

impl Default for UncapturedEnvironment {
    fn default() -> Self {
        Self {
            changes: watch::channel(CaptureGeneration::FIRST).0,
        }
    }
}

impl HostEnvironment for UncapturedEnvironment {
    fn current(&self) -> Capture {
        Capture {
            generation: CaptureGeneration::FIRST,
            state: CaptureState::Failed(CaptureFailure::NotStarted),
        }
    }

    fn recapture(&self) -> CaptureGeneration {
        CaptureGeneration::FIRST
    }

    fn changes(&self) -> watch::Receiver<CaptureGeneration> {
        self.changes.subscribe()
    }
}

pub async fn settled(environment: &dyn HostEnvironment) -> Capture {
    nessa_timer::clock::timeout(
        nessa_login_shell::SETTLE_LIMIT,
        settled_unbounded(environment),
    )
    .await
    .unwrap_or_else(|_| environment.current())
}

async fn settled_unbounded(environment: &dyn HostEnvironment) -> Capture {
    let mut changes = environment.changes();
    loop {
        let capture = environment.current();
        if !matches!(capture.state, CaptureState::InFlight) {
            return capture;
        }
        if changes.changed().await.is_err() {
            return environment.current();
        }
    }
}

pub struct ShellEnvironment {
    inner: Arc<Inner>,
}

struct Inner {
    shell: Arc<dyn LoginShell>,
    request: CaptureRequest,
    excluded: Vec<PathBuf>,
    running: Mutex<Running>,
    changes: watch::Sender<CaptureGeneration>,
}

struct Running {
    capture: Capture,
    cancel: Arc<CaptureCancel>,
    worker: Option<thread::JoinHandle<()>>,
}

impl ShellEnvironment {
    pub fn start(
        shell: Arc<dyn LoginShell>,
        request: CaptureRequest,
        excluded: Vec<PathBuf>,
    ) -> Self {
        let environment = Self {
            inner: Arc::new(Inner {
                shell,
                request,
                excluded,
                running: Mutex::new(Running {
                    capture: Capture {
                        generation: CaptureGeneration::FIRST,
                        state: CaptureState::InFlight,
                    },
                    cancel: Arc::new(CaptureCancel::default()),
                    worker: None,
                }),
                changes: watch::channel(CaptureGeneration::FIRST).0,
            }),
        };
        {
            let mut running = environment.inner.lock();
            Inner::start_worker(&environment.inner, &mut running, None);
        }
        environment
    }
}

impl Inner {
    fn lock(&self) -> std::sync::MutexGuard<'_, Running> {
        self.running
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn spawn(
        inner: &Arc<Self>,
        generation: CaptureGeneration,
        cancel: Arc<CaptureCancel>,
        previous: Option<thread::JoinHandle<()>>,
    ) -> Option<thread::JoinHandle<()>> {
        let inner = inner.clone();
        thread::Builder::new()
            .name("nessa-login-shell".into())
            .spawn(move || {
                if let Some(previous) = previous {
                    let _ = previous.join();
                }
                if cancel.is_cancelled() {
                    return;
                }
                let state = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    inner.capture(&cancel)
                }))
                .unwrap_or(Some(CaptureState::Failed(CaptureFailure::ShellFailed)));
                inner.finish(generation, state);
            })
            .ok()
    }

    fn start_worker(
        inner: &Arc<Self>,
        running: &mut Running,
        previous: Option<thread::JoinHandle<()>>,
    ) {
        let generation = running.capture.generation;
        running.worker = Inner::spawn(inner, generation, running.cancel.clone(), previous);
        if running.worker.is_none() {
            running.capture.state = CaptureState::Failed(CaptureFailure::ShellFailed);
        }
    }

    fn capture(&self, cancel: &CaptureCancel) -> Option<CaptureState> {
        match self.shell.capture(&self.request, cancel) {
            Ok(report) => Some(CaptureState::Ready(Arc::new(self.environment(report)))),
            Err(ShellError::Cancelled) => None,
            Err(ShellError::TimedOut) => Some(CaptureState::Failed(CaptureFailure::TimedOut)),
            Err(ShellError::TooMuchOutput) => {
                Some(CaptureState::Failed(CaptureFailure::TooMuchOutput))
            }
            Err(ShellError::Failed) => Some(CaptureState::Failed(CaptureFailure::ShellFailed)),
        }
    }

    fn environment(&self, report: ShellReport) -> CapturedEnvironment {
        let path = self
            .excluded
            .iter()
            .try_fold(report.path, |path, directory| path.excluding(directory));
        let mut selectors = BTreeMap::new();
        let mut plumbing = BTreeMap::new();
        for (name, value) in report.values {
            match self.request.role(&name) {
                Some(ShellVariableRole::Selector) => {
                    selectors.insert(name, value);
                }
                Some(ShellVariableRole::Plumbing | ShellVariableRole::ProviderFile) => {
                    plumbing.insert(name, value);
                }
                Some(ShellVariableRole::Credential) | None => {}
            }
        }
        let credential_names = report
            .credential_names
            .into_iter()
            .filter(|name| self.request.role(name) == Some(ShellVariableRole::Credential))
            .collect();
        CapturedEnvironment::new(
            path.map(|path| path.entries().map(PathBuf::from).collect())
                .unwrap_or_default(),
            selectors,
            plumbing,
            credential_names,
        )
    }

    fn finish(&self, generation: CaptureGeneration, state: Option<CaptureState>) {
        let Some(state) = state else {
            return;
        };
        let mut running = self.lock();
        if running.capture.generation != generation {
            return;
        }
        running.capture.state = state;
        drop(running);
        self.changes.send_replace(generation);
    }
}

impl HostEnvironment for ShellEnvironment {
    fn current(&self) -> Capture {
        self.inner.lock().capture.clone()
    }

    fn recapture(&self) -> CaptureGeneration {
        let mut running = self.inner.lock();
        running.cancel.cancel();
        let generation = running.capture.generation.next();
        let cancel = Arc::new(CaptureCancel::default());
        let previous = running.worker.take();
        running.capture = Capture {
            generation,
            state: CaptureState::InFlight,
        };
        running.cancel = cancel;
        Inner::start_worker(&self.inner, &mut running, previous);
        drop(running);
        self.inner.changes.send_replace(generation);
        generation
    }

    fn changes(&self) -> watch::Receiver<CaptureGeneration> {
        self.inner.changes.subscribe()
    }
}

impl Drop for ShellEnvironment {
    fn drop(&mut self) {
        self.inner.lock().cancel.cancel();
    }
}

#[cfg(test)]
#[path = "../../../tests/agents/host_environment.rs"]
mod tests;
