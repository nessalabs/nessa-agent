use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;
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
