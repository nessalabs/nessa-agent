#![allow(clippy::disallowed_types)]

use std::{
    collections::BTreeMap,
    ffi::OsString,
    io,
    path::Path,
    pin::Pin,
    task::{Context, Poll},
    time::Duration,
};

use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::providers::{CloseOutcome, HarnessControl};
use nessa_types::agents::launch::OpeningLease;
use tokio::{
    io::{AsyncRead, ReadBuf},
    process::Command,
};

use crate::process::{Process, ProcessScope};

pub(crate) struct FailedStartOutput(pub(crate) AgentError);

impl AsyncRead for FailedStartOutput {
    fn poll_read(
        self: Pin<&mut Self>,
        _cx: &mut Context<'_>,
        _buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Poll::Ready(Err(io::Error::other(self.0.to_string())))
    }
}

pub(crate) struct NoStartedChild;

impl HarnessControl for NoStartedChild {
    fn cleanup(
        &mut self,
        _grace: Duration,
        _kill_timeout: Duration,
    ) -> nessa_agent_ports::agent_execution::providers::HarnessCleanupFuture<'_> {
        Box::pin(async { Ok(CloseOutcome { forced: false }) })
    }
}

pub(crate) fn probe_process(
    program: &Path,
    args: &[String],
    environment: &BTreeMap<OsString, OsString>,
    directory: &Path,
    lease: Box<dyn OpeningLease>,
) -> Result<ProcessScope, AgentError> {
    let mut command = Command::new(program);
    command
        .args(args)
        .env_clear()
        .envs(environment)
        .current_dir(directory);
    ProcessScope::spawn_admitted(command, lease)
}

pub(crate) fn spawn_usage_command(
    program: &Path,
    args: &[OsString],
    environment: &[(OsString, OsString)],
    directory: &Path,
) -> Result<ProcessScope, AgentError> {
    let mut command = Command::new(program);
    command
        .args(args)
        .current_dir(directory)
        .env_clear()
        .envs(environment.iter().map(|(key, value)| (key, value)));
    ProcessScope::spawn(command)
}

impl ProcessScope {
    pub(crate) async fn wait_exit_status(&mut self) -> Option<std::process::ExitStatus> {
        match &mut self.process {
            Process::Local(local) => local.child.wait().await.ok(),
            Process::Remote(_) => None,
        }
    }
}
