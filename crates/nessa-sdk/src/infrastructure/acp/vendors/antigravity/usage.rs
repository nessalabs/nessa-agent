//! The usage read ([AGENT-021]): `agy usage --output-format json` with the
//! agent's own launch environment, at most one in flight per account, shared
//! by every turn waiting on it, and nothing kept once it settles. A waiter
//! that leaves detaches; the process is killed only when the last one left.
//!
//! [AGENT-021]: ../../../../../../../docs/state/services/sdk/runtime/antigravity-usage-read.md
#![allow(clippy::disallowed_types)]

use crate::infrastructure::acp::executions::usage_limit::UsageRead;
use crate::infrastructure::acp::sessions::AcpConfig;
use serde_json::Value;
use std::collections::HashMap;
use std::ffi::OsString;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::process::Stdio;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;
use tokio::process::Command;
use tokio::sync::watch;

/// How long a turn waits for Google's answer before its limit stays Unknown.
const BOUND: Duration = Duration::from_secs(10);

type Answer = Option<Arc<Value>>;
type Settled = watch::Receiver<Option<Answer>>;
/// A read in flight. Each waiter holds a receiver, and only waiters do, so
/// the read is killed exactly when the last one left.
type Read = Arc<watch::Sender<Option<Answer>>>;

/// The read in flight for each account, keyed by the `HOME` agy finds its
/// login through.
static IN_FLIGHT: LazyLock<Mutex<HashMap<OsString, Read>>> = LazyLock::new(Default::default);

/// One account's usage read.
pub(super) struct AgyUsage {
    program: PathBuf,
    arguments: Vec<OsString>,
    environment: Vec<(OsString, OsString)>,
    account: OsString,
}

impl AgyUsage {
    /// The read for the agent `config` launches: its own program and launch
    /// arguments, `acp` swapped for `usage --output-format json`, in its own
    /// environment.
    pub(super) fn new(config: &AcpConfig) -> Self {
        let environment: Vec<(OsString, OsString)> = config
            .environment
            .iter()
            .chain(&config.runtime_environment)
            .chain(&config.credential_environment)
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        let account = environment
            .iter()
            .rev()
            .find(|(key, _)| key == "HOME")
            .map(|(_, value)| value.clone())
            .unwrap_or_default();
        let mut arguments: Vec<OsString> = config.command_arguments().map(OsString::from).collect();
        if arguments.last().is_some_and(|last| last == "acp") {
            arguments.pop();
        }
        arguments.extend(["usage", "--output-format", "json"].map(OsString::from));
        Self {
            program: config.executable.executable().to_path_buf(),
            arguments,
            environment,
            account,
        }
    }

    /// The account's read in flight, or a new one.
    fn join(&self) -> Settled {
        let mut in_flight = IN_FLIGHT
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(read) = in_flight.get(&self.account) {
            return read.subscribe();
        }
        let (answer, settled) = watch::channel(None);
        let answer: Read = Arc::new(answer);
        in_flight.insert(self.account.clone(), answer.clone());
        let mut command = Command::new(&self.program);
        command
            .args(&self.arguments)
            .env_clear()
            .envs(self.environment.iter().map(|(key, value)| (key, value)))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        let account = self.account.clone();
        tokio::spawn(async move {
            let read = tokio::select! {
                output = command.output() => output
                    .ok()
                    .filter(|output| output.status.success())
                    .and_then(|output| serde_json::from_slice::<Value>(&output.stdout).ok())
                    .map(Arc::new),
                () = nessa_timer::clock::sleep(BOUND) => None,
                () = answer.closed() => None,
            };
            let _ = answer.send(Some(read));
            let mut in_flight = IN_FLIGHT
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if in_flight
                .get(&account)
                .is_some_and(|read| Arc::ptr_eq(read, &answer))
            {
                in_flight.remove(&account);
            }
        });
        settled
    }
}

impl UsageRead for AgyUsage {
    fn read(&self) -> Pin<Box<dyn Future<Output = Option<Value>> + Send + '_>> {
        let mut settled = self.join();
        Box::pin(async move {
            let answer = settled
                .wait_for(Option::is_some)
                .await
                .ok()?
                .clone()
                .flatten();
            answer.map(|value| (*value).clone())
        })
    }
}
