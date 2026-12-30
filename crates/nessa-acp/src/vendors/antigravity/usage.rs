//! The usage read ([AGENT-021]): `agy usage --output-format json` with the
//! agent's own launch environment, at most one in flight per account, shared
//! by every turn waiting on it, and nothing kept once it settles. A waiter
//! that leaves detaches; the process is killed only when the last one left.
//!
//! [AGENT-021]: ../../../../../../../docs/state/services/sdk/runtime/antigravity-usage-read.md

use crate::executions::usage_limit::UsageRead;
use crate::process::{spawn_usage_command, ProcessOutput, ProcessScope};
use crate::sessions::AcpConfig;
use nessa_agent_ports::agent_execution::providers::ExecutableUseSnapshot;
use nessa_agent_ports::clock::Clock;
use serde_json::Value;
use std::collections::HashMap;
use std::ffi::OsString;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::sync::watch;

/// How long a turn waits for Google's answer before its limit stays Unknown.
const BOUND: Duration = Duration::from_secs(10);

const MAX_USAGE_OUTPUT_BYTES: usize = 256 * 1024;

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
    executable: ExecutableUseSnapshot,
    clock: Arc<dyn Clock>,
    shutdown_grace: Duration,
    kill_timeout: Duration,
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
            executable: config.executable.clone(),
            clock: Arc::clone(&config.clock),
            shutdown_grace: config.shutdown_grace,
            kill_timeout: config.kill_timeout,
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
        let key = self.command.clone();
        let executable = self.executable.clone();
        let clock = Arc::clone(&self.clock);
        let shutdown_grace = self.shutdown_grace;
        let kill_timeout = self.kill_timeout;
        tokio::spawn(async move {
            let read = run_usage_read(
                &key,
                &executable,
                clock.as_ref(),
                shutdown_grace,
                kill_timeout,
                &answer,
            )
            .await;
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

async fn run_usage_read(
    command: &Command,
    executable: &ExecutableUseSnapshot,
    clock: &dyn Clock,
    shutdown_grace: Duration,
    kill_timeout: Duration,
    answer: &Read,
) -> Answer {
    let mut guard = executable.admit().ok()?;
    let spawned = spawn_usage_command(
        &command.program,
        &command.arguments,
        &command.environment,
        &command.workspace,
    );
    guard.spawned();
    let mut scope = match spawned {
        Ok(scope) => scope,
        Err(_) => {
            let _ = guard.release();
            return None;
        }
    };
    drop(scope.stdin.take());
    scope.stop_keeping_stderr();
    let read = match scope.stdout.take() {
        Some(stdout) => {
            let deadline = clock.now() + BOUND;
            tokio::select! {
                result = read_bounded_json(&mut scope, stdout) => result,
                () = clock.sleep_until(deadline) => None,
                () = answer.closed() => None,
            }
        }
        None => None,
    };
    if scope.cleanup(shutdown_grace, kill_timeout).await.is_ok() {
        let _ = guard.release();
    } else {
        tracing::warn!("antigravity usage process cleanup uncertain; retaining executable use");
    }
    read
}

async fn read_bounded_json(scope: &mut ProcessScope, stdout: ProcessOutput) -> Answer {
    let mut bytes = Vec::new();
    let mut reader = stdout.take(MAX_USAGE_OUTPUT_BYTES as u64 + 1);
    reader.read_to_end(&mut bytes).await.ok()?;
    if bytes.len() > MAX_USAGE_OUTPUT_BYTES {
        return None;
    }
    let status = scope.wait_exit_status().await?;
    if !status.success() {
        return None;
    }
    serde_json::from_slice::<Value>(&bytes).ok().map(Arc::new)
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

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use nessa_agent_ports::agent_execution::providers::{
        ExecutableUse, ExecutableUseAdmissionFailure, ExecutableUseError, ExecutableUseGuard,
    };
    use nessa_agent_ports::clock::{ClockInstant, ClockSleep, RuntimeClock};
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, Ordering};

    struct DenyingExecutableUse {
        executable: PathBuf,
        called: Arc<AtomicBool>,
    }
    impl ExecutableUse for DenyingExecutableUse {
        fn executable(&self) -> &Path {
            &self.executable
        }
        fn admit(&self) -> Result<Box<dyn ExecutableUseGuard>, ExecutableUseAdmissionFailure> {
            self.called.store(true, Ordering::SeqCst);
            Err(ExecutableUseAdmissionFailure::without_owner(
                ExecutableUseError::new("refused"),
            ))
        }
    }

    struct ImmediateDeadlineClock;
    impl Clock for ImmediateDeadlineClock {
        fn now(&self) -> ClockInstant {
            ClockInstant::from_origin(Duration::ZERO)
        }
        fn unix_ms_at(&self, _at: ClockInstant) -> u64 {
            0
        }
        fn sleep_until(&self, _deadline: ClockInstant) -> ClockSleep {
            Box::pin(async {})
        }
    }

    fn usage_for(
        script: PathBuf,
        workspace: PathBuf,
        executable: ExecutableUseSnapshot,
        clock: Arc<dyn Clock>,
    ) -> AgyUsage {
        AgyUsage {
            command: Command {
                program: script,
                workspace,
                arguments: ["usage", "--output-format", "json"]
                    .map(OsString::from)
                    .to_vec(),
                environment: Vec::new(),
            },
            executable,
            clock,
            shutdown_grace: Duration::from_secs(1),
            kill_timeout: Duration::from_secs(1),
        }
    }

    #[tokio::test]
    async fn usage_read_respects_executable_admission_refusal() {
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("agy-refused");
        std::fs::write(&script, "#!/bin/sh\necho '{\"ok\":true}'\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o700)).unwrap();

        let called = Arc::new(AtomicBool::new(false));
        let snapshot = ExecutableUseSnapshot::new(
            script.clone(),
            Arc::new(DenyingExecutableUse {
                executable: script.clone(),
                called: Arc::clone(&called),
            }),
        )
        .unwrap();
        let usage = usage_for(
            script,
            dir.path().to_path_buf(),
            snapshot,
            Arc::new(RuntimeClock::new()),
        );

        assert_eq!(usage.read().await, None);
        assert!(called.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn usage_read_rejects_oversized_stdout() {
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("agy-oversized");
        let payload_len = MAX_USAGE_OUTPUT_BYTES + 1024;
        std::fs::write(
            &script,
            format!("#!/bin/sh\nhead -c {payload_len} /dev/zero | tr '\\0' 'a'\n"),
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o700)).unwrap();

        let snapshot = ExecutableUseSnapshot::unmanaged(script.clone());
        let usage = usage_for(
            script,
            dir.path().to_path_buf(),
            snapshot,
            Arc::new(RuntimeClock::new()),
        );

        assert_eq!(usage.read().await, None);
    }

    #[tokio::test]
    async fn usage_read_uses_injected_clock_for_bound() {
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("agy-slow");
        std::fs::write(&script, "#!/bin/sh\nsleep 30\necho '{\"ok\":true}'\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o700)).unwrap();

        let snapshot = ExecutableUseSnapshot::unmanaged(script.clone());
        let usage = usage_for(
            script,
            dir.path().to_path_buf(),
            snapshot,
            Arc::new(ImmediateDeadlineClock),
        );

        assert_eq!(usage.read().await, None);
    }
}
