//! Where a binding starts its harness when that is not this machine.
//!
//! ```text
//! binding.on_host(host) ──▶ same binding, launching through `host`
//!     open ──▶ HarnessHost::start(HarnessLaunch) ──▶ HarnessProcess
//!                                                    ├─ input  (harness stdin)
//!                                                    ├─ output (harness stdout)
//!                                                    └─ control.cleanup ──▶ CloseOutcome
//! ```
//!
//! Arrows are calls and what they hand back. The binding stays where the
//! conversation is kept and speaks its agent protocol over `input` and
//! `output` exactly as it does to a child process of its own; the host runs
//! the harness process next to its files, supervises its process tree, and
//! reports what releasing it took. A host chooses the executable, its
//! arguments, the account's own variables and the credentials it signs in
//! with: [`HarnessLaunch`] carries only what the binding itself sets for one
//! launch, never a credential and never a path on this machine.
#![deny(missing_docs)]

use super::CloseOutcome;
use crate::agent_execution::agents::AgentError;
use std::{
    collections::BTreeMap,
    ffi::OsString,
    future::Future,
    path::{Path, PathBuf},
    pin::Pin,
    sync::Arc,
    time::Duration,
};
use tokio::io::{AsyncRead, AsyncWrite};

/// What a binding sets for one launch of its harness on a host: the
/// variables that select its model, its output budget and its preset. The
/// host adds its own executable, arguments, account variables and
/// credentials; none of those come from here.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HarnessLaunch {
    /// Binding-owned variables, in addition to the host's own.
    pub environment: BTreeMap<OsString, OsString>,
    /// For a host whose [`HarnessHost::paths_here`] is `true`: what the
    /// binding would start on this machine itself, without its credentials.
    /// `None` for every other host.
    pub here: Option<HereLaunch>,
}

/// The command a binding starts on this machine, given to a host that runs
/// its harness here: the executable, the arguments, and the configured
/// variables with the binding's own. The binding admits the launch before
/// calling [`HarnessHost::start`] and owns its [`super::ExecutableUseGuard`];
/// credentials are never in it because the host supplies the harness's sign-in.
#[derive(Clone)]
pub struct HereLaunch {
    /// The configured executable, already admitted by the binding for this
    /// start. Hosts spawn [`super::ExecutableUseSnapshot::executable`] without
    /// calling [`super::ExecutableUseSnapshot::admit`] again.
    pub executable: super::ExecutableUseSnapshot,
    /// The staged runtime paths, then the configured arguments.
    pub arguments: Vec<OsString>,
    /// The configured identity and runtime variables, then the binding's,
    /// then what this open alone was granted.
    pub environment: BTreeMap<OsString, OsString>,
    /// The chat's resolved workspace: the child's working directory.
    pub workspace: std::path::PathBuf,
}

/// Prints the variables' names and never their values: one may be a pass the
/// open was granted.
impl std::fmt::Debug for HereLaunch {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names: Vec<_> = self.environment.keys().collect();
        formatter
            .debug_struct("HereLaunch")
            .field("executable", &self.executable)
            .field("arguments", &self.arguments)
            .field("environment", &names)
            .field("workspace", &self.workspace)
            .finish()
    }
}

impl PartialEq for HereLaunch {
    fn eq(&self, other: &Self) -> bool {
        self.executable.executable() == other.executable.executable()
            && self.arguments == other.arguments
            && self.environment == other.environment
            && self.workspace == other.workspace
    }
}

impl Eq for HereLaunch {}

/// The answer to a [`HarnessCleanupFuture`]: what releasing the harness's
/// process tree took, or why it is not known to be released.
pub type HarnessCleanupFuture<'a> =
    Pin<Box<dyn Future<Output = Result<CloseOutcome, AgentError>> + Send + 'a>>;

/// How the binding stops a harness a host started.
///
/// Dropping it without a confirmed [`Self::cleanup`] must still ask the host
/// to stop the process tree, by force: a dropped handle is never permission
/// for the harness to keep running.
pub trait HarnessControl: Send {
    /// Release the harness: its input is already closed, so it has `grace` to
    /// leave by itself, then the host stops its process tree, waiting at most
    /// `kill_timeout` for each step. `Ok` is the host's confirmation that the
    /// tree is gone, `forced` saying whether a signal was needed;
    /// [`AgentError::CleanupUncertain`] is anything less, including a host
    /// that could not be asked or did not answer.
    fn cleanup(&mut self, grace: Duration, kill_timeout: Duration) -> HarnessCleanupFuture<'_>;
}

/// One harness a host started, as the binding talks to it.
pub struct HarnessProcess {
    /// The harness's standard input. Shutting it down is the end-of-input the
    /// agent protocol asks a harness to leave on.
    pub input: Box<dyn AsyncWrite + Send + Unpin>,
    /// The harness's standard output. End of stream is the harness gone or
    /// the host no longer reachable; either way nothing more arrives.
    pub output: Box<dyn AsyncRead + Send + Unpin>,
    /// How it is stopped.
    pub control: Box<dyn HarnessControl>,
}

/// A host's explicit mapping from a configured MCP stand-in to its remote
/// equivalent. Returning no command leaves that server unavailable on this host.
/// This does not authorize a tool call: the stand-in's scoped grant still does.
pub trait HarnessMcpRelay: Send + Sync {
    /// Map a locally configured stand-in without running its local executable.
    /// Implementations accept only configurations their transport actually serves.
    fn command(&self, program: &Path, arguments: &[String]) -> Option<(PathBuf, Vec<String>)>;
}

/// A machine other than this one that a binding can start its harness on.
pub trait HarnessHost: Send + Sync {
    /// An explicit transport for this gateway's scoped MCP stand-ins. Hosts
    /// without one receive no local MCP configuration or stand-in credentials.
    fn mcp_relay(&self) -> Option<&dyn HarnessMcpRelay> {
        None
    }
    /// The shell command, run on the host, that prints the harness's model
    /// credential, when the host gives the harness one. Claude takes it as its
    /// session's `apiKeyHelper`.
    fn model_credential_helper(&self) -> Option<String> {
        None
    }

    /// Whether the harness runs on this machine, in [`Self::workspace`] as
    /// this machine names it, so a path the harness names resolves here. A
    /// host elsewhere answers `false`: nothing there resolves here, and every
    /// read review is the deny class.
    fn paths_here(&self) -> bool {
        false
    }

    /// The variables that choose the harness's native context on a host
    /// that runs it here ([`Self::paths_here`]), such as its config home.
    /// They join the configuration's identity environment, so a saved
    /// conversation resumes only into the context it was saved in.
    fn context_environment(&self) -> Vec<(OsString, OsString)> {
        Vec::new()
    }
    /// The directory on the host the harness works in: its working
    /// directory and the agent protocol's session workspace. Absolute.
    fn workspace(&self) -> &Path;
    /// Start the harness for `launch`. Answers at once, without waiting for
    /// the host: a harness the host then fails to start is an output that
    /// ends before the agent protocol's first answer, which the binding
    /// already reports as a failed start, and a cleanup that confirms
    /// nothing ran.
    ///
    /// # Errors
    /// The typed reason nothing could be asked of the host at all, such as
    /// [`AgentError::Closed`] once its connection is gone.
    fn start(&self, launch: HarnessLaunch) -> Result<HarnessProcess, AgentError>;
}

/// Borrowed identity of the host a provider factory uses for its harness.
/// Local identities compare equal; hosted identities compare the captured Arc
/// owner, independently of workspace spelling or launch configuration. This view
/// exposes no host handle and carries no persistent identity across restarts.
///
/// ```
/// use nessa_agent_ports::agent_execution::providers::HarnessHostIdentity;
/// assert!(HarnessHostIdentity::local() == HarnessHostIdentity::local());
/// ```
#[derive(Clone, Copy)]
pub struct HarnessHostIdentity<'host> {
    host: Option<&'host Arc<dyn HarnessHost>>,
}
impl<'host> HarnessHostIdentity<'host> {
    /// Assert that this factory starts its harness in this process's local environment.
    pub const fn local() -> Self {
        Self { host: None }
    }
    /// Borrow the factory's captured host owner without granting start authority.
    /// The view cannot outlive the borrowed Arc and does not acquire another owner.
    pub fn hosted(host: &'host Arc<dyn HarnessHost>) -> Self {
        Self { host: Some(host) }
    }
}
impl PartialEq for HarnessHostIdentity<'_> {
    fn eq(&self, other: &Self) -> bool {
        match (self.host, other.host) {
            (None, None) => true,
            (Some(left), Some(right)) => Arc::ptr_eq(left, right),
            _ => false,
        }
    }
}
impl Eq for HarnessHostIdentity<'_> {}

struct HostRelay(Arc<dyn HarnessHost>);

impl HarnessMcpRelay for HostRelay {
    fn command(&self, program: &Path, arguments: &[String]) -> Option<(PathBuf, Vec<String>)> {
        self.0.mcp_relay()?.command(program, arguments)
    }
}

#[doc(hidden)]
pub fn relay_of(host: &Arc<dyn HarnessHost>) -> Option<Arc<dyn HarnessMcpRelay>> {
    host.mcp_relay()?;
    Some(Arc::new(HostRelay(host.clone())))
}
