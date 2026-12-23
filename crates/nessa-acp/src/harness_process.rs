//! A harness started on this machine for someone else's binding: the
//! process tree an environment supervises when the binding that speaks to it
//! runs elsewhere (`HarnessHost` on that side).
//!
//! ```text
//! spawn(command) ──▶ SupervisedHarness ──cleanup(grace, kill)──▶ CloseOutcome
//!        └──▶ stdin / stdout, carried to the binding by the environment
//! ```
//!
//! Arrows are calls and what they hand back. It is the same process scope a
//! binding gives its own child — a process group of its own, stderr drained
//! and never kept, end-of-input first, then a signal, then a forced kill, each
//! within its budget — so cleanup evidence means the same wherever the harness
//! ran.
// A process adapter: it starts and holds subprocesses for a port its caller
// owns (scripts/workspace-lints.test.mjs lists it).
#![allow(clippy::disallowed_types)]
#![deny(missing_docs)]

#[cfg(unix)]
pub use super::process::spawn_held_std;
use super::process::{ProcessInput, ProcessOutput, ProcessScope};
use nessa_agent_engine::agent_execution::{
    agents::AgentError,
    providers::{CloseOutcome, HarnessCleanupFuture, HarnessControl, HarnessProcess},
};
use std::{ffi::OsString, path::Path, time::Duration};
use tokio::process::{ChildStdin, ChildStdout, Command};

/// One harness process tree this machine runs and is answerable for.
///
/// Dropping it without a confirmed [`Self::cleanup`] kills its process group.
pub struct SupervisedHarness {
    scope: ProcessScope,
}

impl SupervisedHarness {
    /// Start `command` in a process group of its own, with piped standard
    /// streams, and hand back its input and output.
    ///
    /// # Errors
    /// [`AgentError::Transport`] when the process could not be started;
    /// nothing runs then.
    pub fn spawn(command: Command) -> Result<(Self, ChildStdin, ChildStdout), AgentError> {
        Self::spawned(command)
    }

    /// [`Self::spawn`], as the [`HarnessProcess`] a host hands a binding.
    ///
    /// # Errors
    /// As [`Self::spawn`].
    pub fn start(command: Command) -> Result<HarnessProcess, AgentError> {
        let (harness, input, output) = Self::spawned(command)?;
        Ok(HarnessProcess {
            input: Box::new(input),
            output: Box::new(output),
            control: Box::new(harness),
        })
    }

    /// [`Self::start`] for `executable` in `workspace`, with exactly
    /// `arguments` and `environment`: nothing of this process's own
    /// environment is passed on.
    ///
    /// # Errors
    /// As [`Self::spawn`].
    pub fn start_program(
        executable: &Path,
        arguments: &[OsString],
        workspace: &Path,
        environment: &[(String, String)],
    ) -> Result<HarnessProcess, AgentError> {
        let mut command = Command::new(executable);
        command
            .args(arguments)
            .current_dir(workspace)
            .env_clear()
            .envs(environment.iter().map(|(name, value)| (name, value)));
        Self::start(command)
    }

    /// Start an isolated harness whose private directory remains owned until
    /// process-tree cleanup is confirmed, including failed or dropped cleanup.
    /// The command factory is given the private directory before spawning,
    /// and may refuse. A refusal, like a failed spawn, comes back as a
    /// harness whose output fails with the cause and whose cleanup releases
    /// the directory; nothing is spawned then.
    ///
    /// # Errors
    /// The private directory could not be made; no unowned process is
    /// returned.
    pub fn start_private(
        command: impl FnOnce(&Path) -> Result<Command, AgentError>,
    ) -> Result<HarnessProcess, AgentError> {
        let mut scope = match ProcessScope::spawn_with_private_directory(command) {
            Ok((scope, _)) => scope,
            Err(failure) => ProcessScope::failed_private_start(failure)?,
        };
        scope.stop_keeping_stderr();
        let input = scope.stdin.take().expect("a private start owns its input");
        let output = scope
            .stdout
            .take()
            .expect("a private start owns its output");
        Ok(HarnessProcess {
            input: Box::new(input),
            output: Box::new(output),
            control: Box::new(Self { scope }),
        })
    }
    fn spawned(command: Command) -> Result<(Self, ChildStdin, ChildStdout), AgentError> {
        Ok(Self::from_scope(ProcessScope::spawn(command)?))
    }
    fn from_scope(mut scope: ProcessScope) -> (Self, ChildStdin, ChildStdout) {
        scope.stop_keeping_stderr();
        let input = match scope.stdin.take() {
            Some(ProcessInput::Local(input)) => input,
            _ => unreachable!("a spawned scope has its child's piped stdin"),
        };
        let output = match scope.stdout.take() {
            Some(ProcessOutput::Local(output)) => output,
            _ => unreachable!("a spawned scope has its child's piped stdout"),
        };
        (Self { scope }, input, output)
    }

    /// Release the process tree: `grace` to leave by itself once its input
    /// is closed (the caller drops the input it was given first), then a
    /// signal, then a forced kill, each waited on for at most `kill_timeout`.
    /// Asking again after a confirmation answers the same confirmation.
    ///
    /// # Errors
    /// [`AgentError::CleanupUncertain`] when the tree is not known to be gone.
    pub async fn cleanup(
        &mut self,
        grace: Duration,
        kill_timeout: Duration,
    ) -> Result<CloseOutcome, AgentError> {
        self.scope.cleanup(grace, kill_timeout).await
    }
}

impl HarnessControl for SupervisedHarness {
    fn cleanup(&mut self, grace: Duration, kill_timeout: Duration) -> HarnessCleanupFuture<'_> {
        Box::pin(SupervisedHarness::cleanup(self, grace, kill_timeout))
    }
}
