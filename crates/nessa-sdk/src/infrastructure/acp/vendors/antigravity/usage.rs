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
use tokio::sync::watch;

/// How long a turn waits for Google's answer before its limit stays Unknown.
const BOUND: Duration = Duration::from_secs(10);

type Answer = Option<Arc<Value>>;
type Settled = watch::Receiver<Option<Answer>>;
/// A read in flight. Each waiter holds a receiver, and only waiters do, so
/// the read is killed exactly when the last one left.
type Read = Arc<watch::Sender<Option<Answer>>>;

/// The read in flight for each exact command: program, arguments and
/// environment, `HOME` (where agy finds its login) among them. Two turns join
/// one read only when they would run the same command, so they get the answer
/// either would have got.
static IN_FLIGHT: LazyLock<Mutex<HashMap<Command, Read>>> = LazyLock::new(Default::default);

/// The usage command, whole.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Command {
    program: PathBuf,
    workspace: PathBuf,
    arguments: Vec<OsString>,
    environment: Vec<(OsString, OsString)>,
}

/// One account's usage read.
pub(super) struct AgyUsage {
    command: Command,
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
        let usage = ["usage", "--output-format", "json"].map(OsString::from);
        let mut arguments: Vec<OsString> = config.command_arguments().map(OsString::from).collect();
        match arguments.iter().position(|argument| argument == "acp") {
            Some(at) => {
                arguments.splice(at..=at, usage);
            }
            None => arguments.extend(usage),
        }
        Self {
            command: Command {
                program: config.executable.executable().to_path_buf(),
                workspace: config.workspace.clone(),
                arguments,
                environment,
            },
        }
    }

    /// The command's read in flight, or a new one. A read every waiter left
    /// is being killed: a new waiter starts its own instead of joining it.
    fn join(&self) -> Settled {
        let mut in_flight = IN_FLIGHT
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(read) = in_flight
            .get(&self.command)
            .filter(|read| read.receiver_count() > 0)
        {
            return read.subscribe();
        }
        let (answer, settled) = watch::channel(None);
        let answer: Read = Arc::new(answer);
        in_flight.insert(self.command.clone(), answer.clone());
        let mut command = tokio::process::Command::new(&self.command.program);
        command
            .args(&self.command.arguments)
            .current_dir(&self.command.workspace)
            .env_clear()
            .envs(
                self.command
                    .environment
                    .iter()
                    .map(|(key, value)| (key, value)),
            )
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        let key = self.command.clone();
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
            let mut in_flight = IN_FLIGHT
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if in_flight
                .get(&key)
                .is_some_and(|read| Arc::ptr_eq(read, &answer))
            {
                in_flight.remove(&key);
            }
            let _ = answer.send(Some(read));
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
