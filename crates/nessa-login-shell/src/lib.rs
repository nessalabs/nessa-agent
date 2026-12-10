#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod infrastructure {
    pub mod account;
}
mod search_path;

pub use infrastructure::account::{account_shell, AccountLoginShell, SETTLE_LIMIT};
pub use search_path::{SearchPath, SearchPathError};

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShellQuestion {
    pub valued: Vec<String>,
    pub credentials: Vec<String>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ShellReport {
    pub path: SearchPath,
    pub values: BTreeMap<String, String>,
    pub credential_names: BTreeSet<String>,
}

impl std::fmt::Debug for ShellReport {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ShellReport")
            .field("values", &self.values.keys().collect::<Vec<_>>())
            .field("credential_names", &self.credential_names)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellError {
    TimedOut,
    TooMuchOutput,
    Failed,
    Cancelled,
}

#[derive(Debug, Default)]
pub struct CaptureCancel(AtomicBool);

impl CaptureCancel {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}
