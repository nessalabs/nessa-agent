//! The one provider every agent launch runs through: its binding, the
//! opening gate before each process starts, and, for an agent whose
//! credential Nessa keeps, that credential read again at each start.
//!
//! ```text
//! LaunchIdentity + AgentProgram ──bind──▶ binding (identity, capabilities, context)
//! open / delete ──▶ kept credential? read it ──▶ bind again with it
//!               ──▶ each process: OpeningGate::admit(identity, purpose) ──▶ lease ──▶ start
//! ```
//!
//! The binding asks the gate before every local process it starts, and the
//! process holds the lease it was given until it ends.
//!
//! An agent whose descriptor names no kept credential variable starts the
//! binding built once. One that names some has every start read the
//! credential source off the async executor, within a deadline, and bound
//! afresh with it; an unavailable or malformed store fails the open before a
//! process starts. Deleting an agent's own record of a session launches it
//! the same way, and every binding launched for that is kept until it settles.

use std::{
    ffi::{OsStr, OsString},
    future::Future,
    pin::Pin,
    sync::Arc,
    time::Duration,
};

use nessa_sdk::{
    application::agent_execution::{
        agents::AgentError,
        providers::{
            AgentProgram, AgentProvider, ApprovalMode, BoundProgram, CredentialEnvironment,
            ExecutionEventStream, HarnessHost, HarnessHostIdentity, ProcessAdmission,
            ProviderIdentity, ProviderObservationFuture, ProviderOpenError, ProviderOpenFuture,
            ProviderOpenRequest, ProviderSessionDeleter, ProviderSessionDeletionFuture,
        },
        traces::LocalTraceStore,
    },
    domain::{
        agent_execution::sessions::ExecutionSessionId,
        effective_capabilities::value_objects::EffectiveCapabilities,
        model_metadata::value_objects::EffortLevel,
    },
};
use nessa_types::agents::launch::{
    LaunchIdentity, OpeningGate, OpeningLease, OpeningPurpose, OpeningRefusal,
};

use crate::agents::application::{
    AgentCredentialFailure, AgentCredentialKind, AgentCredentialSource, LaunchLease,
};
use crate::conversation::application::LaunchedDeletions;
use nessa_protocol::agents::AgentId;

const CREDENTIAL_READ_DEADLINE: Duration = Duration::from_secs(3);

/// One agent launch's provider: the only way composition runs an agent.
#[derive(Clone)]
pub struct LaunchedProvider {
    identity: LaunchIdentity,
    program: Arc<dyn AgentProgram>,
    admission: Arc<dyn ProcessAdmission>,
    credentials: Option<Arc<dyn AgentCredentialSource>>,
    fixed: Option<(Arc<dyn AgentCredentialSource>, Option<AgentCredentialKind>)>,
    built: Arc<dyn AgentProvider>,
    deleter: Arc<dyn ProviderSessionDeleter>,
    deleting: Arc<LaunchedDeletions<Launched>>,
}

/// What [`LaunchedProvider::launch`] built: the provider and the binding's own
/// account of how it deletes and sandboxes.
pub struct Launch {
    /// Runs the agent.
    pub provider: Arc<LaunchedProvider>,
    /// The sandbox profiles the binding declares.
    pub sandbox: nessa_sdk::domain::agent_execution::leases::SandboxProfiles,
}

impl LaunchedProvider {
    pub fn launch(
        identity: LaunchIdentity,
        gate: Arc<dyn OpeningGate>,
        program: Arc<dyn AgentProgram>,
        credentials: Option<Arc<dyn AgentCredentialSource>>,
    ) -> Result<Launch, AgentError> {
        let admission: Arc<dyn ProcessAdmission> = Arc::new(GateAdmission {
            gate,
            identity: identity.clone(),
        });
        let has_kept = !kept_environment(identity.agent).is_empty();
        let fixed = credentials.clone().filter(|_| !has_kept).map(|records| {
            (
                records,
                keyed_kind(identity.agent, program.credentials()).flatten(),
            )
        });
        let credentials = credentials.filter(|_| has_kept);
        let BoundProgram {
            provider,
            deleter,
            sandbox,
        } = program.bind(program.credentials().clone(), admission.clone())?;
        Ok(Launch {
            provider: Arc::new(Self {
                identity,
                program,
                admission,
                credentials,
                fixed,
                built: provider,
                deleter,
                deleting: Arc::new(LaunchedDeletions::default()),
            }),
            sandbox,
        })
    }

    async fn opening(
        &self,
        session: Option<&str>,
    ) -> Result<(Arc<dyn AgentProvider>, Option<LaunchLease>), ProviderOpenError> {
        let agent = self.identity.agent;
        match (&self.credentials, &self.fixed) {
            (Some(credentials), _) => {
                let (bound, kind) = self.current(credentials).await?;
                let lease = session.and_then(|session| credentials.launched(session, agent, kind));
                Ok((bound.provider, lease))
            }
            (None, Some((records, kind))) => Ok((
                self.built.clone(),
                session.and_then(|session| records.launched(session, agent, *kind)),
            )),
            (None, None) => Ok((self.built.clone(), None)),
        }
    }

    /// The identity every opening of this provider is admitted under.
    pub fn launch_identity(&self) -> &LaunchIdentity {
        &self.identity
    }

    /// A binding launched with the credential current now, configured as
    /// this provider is, and the kind of credential it carries.
    async fn current(
        &self,
        credentials: &Arc<dyn AgentCredentialSource>,
    ) -> Result<(BoundProgram, Option<AgentCredentialKind>), ProviderOpenError> {
        let agent = self.identity.agent;
        let environment = read_credential_environment(
            agent,
            self.program.credentials().clone(),
            credentials.clone(),
            CREDENTIAL_READ_DEADLINE,
        )
        .await?;
        let kind = launched_kind(agent, &environment);
        let bound = self
            .program
            .bind(environment, self.admission.clone())
            .map_err(ProviderOpenError::no_resources)?;
        let provider = bound
            .provider
            .with_model_configuration(
                self.built.approval_mode(),
                self.built.effort_level(),
                self.built.traces(),
            )
            .map_err(ProviderOpenError::no_resources)?;
        Ok((BoundProgram { provider, ..bound }, kind))
    }

    async fn deleter(&self) -> Result<Arc<dyn ProviderSessionDeleter>, AgentError> {
        let Some(credentials) = &self.credentials else {
            return Ok(self.deleter.clone());
        };
        let deleter = self
            .current(credentials)
            .await
            .map_err(|failure| failure.cause().clone())?
            .0
            .deleter;
        let launched = Arc::new(Launched(deleter.clone()));
        self.deleting.push(launched);
        Ok(deleter)
    }
}

impl ProviderSessionDeleter for LaunchedProvider {
    fn delete_session(&self, session: ExecutionSessionId) -> ProviderSessionDeletionFuture<'_> {
        Box::pin(async move { self.deleter().await?.delete_session(session).await })
    }
    fn delete_session_in(
        &self,
        session: ExecutionSessionId,
        environment: Vec<(OsString, OsString)>,
    ) -> ProviderSessionDeletionFuture<'_> {
        Box::pin(async move {
            self.deleter()
                .await?
                .delete_session_in(session, environment)
                .await
        })
    }
    fn settled(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async move {
            self.deleter.settled().await;
            self.deleting.settled().await;
        })
    }
    fn cleanup_outstanding(&self) -> bool {
        self.deleter.cleanup_outstanding() || self.deleting.cleanup_outstanding()
    }
}

impl AgentProvider for LaunchedProvider {
    fn offered(&self) -> bool {
        self.built.offered()
    }
    fn restores_saved_context(&self, saved: &ExecutionSessionId, has_invocations: bool) -> bool {
        self.built.restores_saved_context(saved, has_invocations)
    }
    fn harness_host_identity(&self) -> HarnessHostIdentity<'_> {
        self.built.harness_host_identity()
    }
    fn effort_level(&self) -> Option<EffortLevel> {
        self.built.effort_level()
    }
    fn model_change_context(&self) -> Option<String> {
        self.built.model_change_context()
    }
    fn served_model_id(&self) -> Option<&str> {
        self.built.served_model_id()
    }
    fn with_model_configuration(
        &self,
        mode: Option<ApprovalMode>,
        effort: Option<EffortLevel>,
        traces: Option<Arc<LocalTraceStore>>,
    ) -> Result<Arc<dyn AgentProvider>, AgentError> {
        Ok(Arc::new(Self {
            built: self.built.with_model_configuration(mode, effort, traces)?,
            ..self.clone()
        }))
    }
    fn approval_mode(&self) -> Option<ApprovalMode> {
        self.built.approval_mode()
    }
    fn native_hooks_allowed(&self) -> bool {
        self.built.native_hooks_allowed()
    }
    fn launch_fingerprint(&self) -> String {
        self.built.launch_fingerprint()
    }
    fn identity(&self) -> ProviderIdentity {
        self.built.identity()
    }
    fn capabilities(&self) -> &EffectiveCapabilities {
        self.built.capabilities()
    }
    fn traces(&self) -> Option<Arc<LocalTraceStore>> {
        self.built.traces()
    }
    /// Starts the binding, which admits each process it spawns. A kept credential is read
    /// for this start: what the process starts with is the one fact a share's
    /// use is asked about while it runs, and a later change of the stored
    /// credential applies from the next start. The launch record's lease
    /// rides on the session's event stream, which lives as long as the
    /// process: when it ends, the record is retired.
    fn open(&self, request: ProviderOpenRequest) -> ProviderOpenFuture<'_> {
        Box::pin(async move {
            let (provider, lease) = self.opening(request.session_key()).await?;
            let mut opened = provider.open(request).await?;
            if let Some(lease) = lease {
                opened.events = Box::new(LeasedEvents {
                    events: opened.events,
                    _lease: lease,
                });
            }
            Ok(opened)
        })
    }

    /// The agent on another machine runs with that machine's own sign-in:
    /// the credential this gateway reads is never sent, so the binding there
    /// is the plain one its host starts.
    fn on_host(&self, host: Arc<dyn HarnessHost>) -> Result<Arc<dyn AgentProvider>, AgentError> {
        self.built.on_host(host)
    }
}

/// The gate, asked for one launch identity: what a binding calls before
/// each process it starts.
struct GateAdmission {
    gate: Arc<dyn OpeningGate>,
    identity: LaunchIdentity,
}

impl ProcessAdmission for GateAdmission {
    fn admit(&self, purpose: OpeningPurpose) -> Result<Box<dyn OpeningLease>, OpeningRefusal> {
        self.gate.admit(&self.identity, purpose)
    }
}

/// A binding one deletion launched, kept until it settles.
struct Launched(Arc<dyn ProviderSessionDeleter>);

impl ProviderSessionDeleter for Launched {
    fn delete_session(&self, session: ExecutionSessionId) -> ProviderSessionDeletionFuture<'_> {
        self.0.delete_session(session)
    }
    fn settled(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        self.0.settled()
    }
    fn cleanup_outstanding(&self) -> bool {
        self.0.cleanup_outstanding()
    }
}

/// `composed` with the credential `source` keeps for `agent` now, for a
/// process that is not a launch of its own. `None` when it cannot be read.
pub async fn current_credentials(
    agent: AgentId,
    composed: CredentialEnvironment,
    source: Arc<dyn AgentCredentialSource>,
) -> Option<CredentialEnvironment> {
    if kept_environment(agent).is_empty() {
        return Some(composed);
    }
    read_credential_environment(agent, composed, source, CREDENTIAL_READ_DEADLINE)
        .await
        .ok()
}

async fn read_credential_environment(
    agent: AgentId,
    environment: CredentialEnvironment,
    credentials: Arc<dyn AgentCredentialSource>,
    deadline: Duration,
) -> Result<CredentialEnvironment, ProviderOpenError> {
    let failure = |failure| credential_open_failure(agent, failure);
    nessa_timer::clock::timeout(
        deadline,
        nessa_telemetry::blocking(move || {
            credential_environment(agent, environment, credentials.as_ref())
        }),
    )
    .await
    .map_err(|_| failure(AgentCredentialFailure::Unavailable))?
    .map_err(|_| failure(AgentCredentialFailure::Unavailable))?
    .map_err(failure)
}

/// `environment` with every kept credential variable of `agent` replaced by
/// the credential `source` holds for it, in the variable its kind is handed
/// in.
pub(crate) fn credential_environment(
    agent: AgentId,
    mut environment: CredentialEnvironment,
    source: &dyn AgentCredentialSource,
) -> Result<CredentialEnvironment, AgentCredentialFailure> {
    let kept = kept_environment(agent);
    for (variable, _) in kept {
        environment.remove(OsStr::new(variable));
    }
    if let Some(credential) = source.read(agent)? {
        let (variable, _) = kept
            .iter()
            .find(|(_, kind)| *kind == credential.kind())
            .ok_or(AgentCredentialFailure::Invalid)?;
        environment.insert((*variable).into(), credential.expose().into());
    }
    Ok(environment)
}

/// For a keyed agent, the sign-in a binding built with `environment` runs
/// on: its key when the environment carries one, else its own login. `None`
/// for an agent that is not keyed.
fn keyed_kind(
    agent: AgentId,
    environment: &CredentialEnvironment,
) -> Option<Option<AgentCredentialKind>> {
    let descriptor = nessa_types::agents::vendors::compiled(agent)?;
    let launch = descriptor
        .launch
        .api_key
        .as_ref()
        .filter(|_| descriptor.kept_environment().is_empty())?;
    Some(
        environment
            .contains_key(OsStr::new(launch.variable))
            .then_some(AgentCredentialKind::ApiKey),
    )
}

/// The kind of credential a launch environment carries, as
/// [`credential_environment`] wrote it.
fn launched_kind(
    agent: AgentId,
    environment: &CredentialEnvironment,
) -> Option<AgentCredentialKind> {
    kept_environment(agent)
        .iter()
        .find(|(variable, _)| environment.contains_key(OsStr::new(variable)))
        .map(|(_, kind)| *kind)
}

fn credential_open_failure(agent: AgentId, failure: AgentCredentialFailure) -> ProviderOpenError {
    let name = nessa_types::agents::vendors::compiled(agent)
        .map_or(agent.name(), |descriptor| descriptor.display_name);
    let detail = match failure {
        AgentCredentialFailure::Unavailable => format!("{name} credential store is unavailable"),
        AgentCredentialFailure::Invalid => {
            format!("{name} credential store returned an invalid value")
        }
    };
    ProviderOpenError::no_resources(AgentError::Configuration(detail))
}

/// A session's event stream that holds its launch record's lease.
struct LeasedEvents {
    events: Box<dyn ExecutionEventStream>,
    _lease: LaunchLease,
}

impl ExecutionEventStream for LeasedEvents {
    fn next(&mut self) -> ProviderObservationFuture<'_> {
        self.events.next()
    }
}

#[cfg(test)]
#[path = "../../../tests/agents/launched_provider.rs"]
mod tests;

fn kept_environment(agent: AgentId) -> &'static [(&'static str, AgentCredentialKind)] {
    nessa_types::agents::vendors::compiled(agent)
        .map_or(&[], |descriptor| descriptor.kept_environment())
}
