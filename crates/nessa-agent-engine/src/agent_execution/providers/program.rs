//! An agent program a host has chosen for one launch, before any process runs.
//!
//! ```text
//! composition ──▶ AgentProgram ──bind(credentials of this start, who admits it)──▶ BoundProgram
//!                                                         provider, deleter, sandbox ◀──┘
//! ```
//!
//! A host that keeps an agent's credential reads it again for every start and
//! binds the program afresh with it. It names no agent program adapter to do so.
#![deny(missing_docs)]

use super::{AgentProvider, ProcessAdmission, ProviderSessionDeleter};
use crate::agent_execution::agents::AgentError;
use nessa_agent_domain::agent_execution::leases::SandboxProfiles;
use nessa_types::agents::AgentId;
use std::{collections::BTreeMap, ffi::OsString, sync::Arc};

/// The variables that carry a launch's credentials, by name.
pub type CredentialEnvironment = BTreeMap<OsString, OsString>;

/// One composed launch of an agent program, which can be bound any number of times.
pub trait AgentProgram: Send + Sync {
    /// The agent this launch runs.
    fn agent(&self) -> AgentId;

    /// The credential variables composition gave this launch.
    fn credentials(&self) -> &CredentialEnvironment;

    /// Build this launch with exactly `credentials` in place of
    /// [`Self::credentials`], asking `admission` before each local process.
    /// Everything else stays as composed. No process starts.
    ///
    /// # Errors
    /// Why the program cannot run as it is composed.
    fn bind(
        &self,
        credentials: CredentialEnvironment,
        admission: Arc<dyn ProcessAdmission>,
    ) -> Result<BoundProgram, AgentError>;
}

/// A program ready to run: the provider that opens its sessions, the way it
/// deletes its own record of a session, and the sandbox profiles it declares.
#[derive(Clone)]
pub struct BoundProgram {
    /// Runs the agent.
    pub provider: Arc<dyn AgentProvider>,
    /// Deletes the agent's own record of a session.
    pub deleter: Arc<dyn ProviderSessionDeleter>,
    /// The sandbox profiles the program declares.
    pub sandbox: SandboxProfiles,
}
