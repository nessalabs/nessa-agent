//! Static policy for the agents that sign in with an API key Nessa keeps
//! (OpenCode and Kiro), shared by selection, readiness, and provider creation.
//!
//! ```text
//! desktop/standalone inputs ─▶ EffectiveKeyedProfile (one per keyed agent)
//!                                  ├─▶ configured/default + image limits
//!                                  └─▶ fresh launch/credential observation
//! ```

use std::os::unix::ffi::OsStrExt;
use std::{ffi::OsString, path::PathBuf};

use nessa_sdk::application::agent_execution::providers::ExecutableUseSnapshot;

use super::{
    agent::{self, AgentRuntime, AgentsConfig, ValidatedKeyedPolicy},
    host_adapter::host_arguments,
};
use crate::agents::application::{AgentCredential, AgentCredentialKind, ProbeFailure};
use nessa_catalog::application::CatalogSnapshot;
use nessa_protocol::agents::AgentId;
use nessa_types::agents::launch::ApiKeyLaunch;
use nessa_types::agents::{vendors, AgentDescriptor};

/// A keyed agent: one whose descriptor says how it runs on a kept API key.
/// Everything else about the keyed agents is the same path.
#[derive(Clone, Copy)]
pub(super) struct KeyedAgent {
    pub(super) agent: AgentId,
    pub(super) launch: &'static ApiKeyLaunch,
    pub(super) descriptor: &'static AgentDescriptor,
}

pub(super) fn keyed(agent: AgentId) -> Option<KeyedAgent> {
    let descriptor = vendors::compiled(agent)?;
    descriptor.launch.api_key.as_ref().map(|launch| KeyedAgent {
        agent,
        launch,
        descriptor,
    })
}

pub(super) fn is_keyed(agent: AgentId) -> bool {
    keyed(agent).is_some()
}

/// Whether `agent`'s current keyed profile is warmed up when the gateway
/// starts.
pub(super) fn warms_up_at_start(agent: AgentId) -> bool {
    keyed(agent).is_some_and(|spec| spec.launch.warm_up_at_start)
}

/// The one static answer composition uses for every decision about one keyed
/// agent.
pub(super) enum EffectiveKeyedProfile {
    Configured(Box<KeyedProfile>),
    InvalidPolicy(String),
    Absent,
}

pub(super) struct KeyedProfile {
    spec: KeyedAgent,
    launch: KeyedLaunchPolicy,
    runtime: KeyedRuntimePolicy,
    credential: KeyedCredentialMode,
    validated: ValidatedKeyedPolicy,
}

enum KeyedLaunchPolicy {
    Host {
        arguments: Vec<String>,
    },
    Explicit {
        command: ExecutableUseSnapshot,
        arguments: Vec<String>,
    },
}

#[derive(Clone)]
struct KeyedRuntimePolicy {
    model: String,
    tools_enabled: bool,
    context_tokens: u32,
    output_tokens: u32,
    mock: bool,
}

pub(super) enum KeyedCredentialMode {
    ScopedStore,
    CapturedEnvironment(CapturedKeyedCredential),
}

pub(super) enum CapturedKeyedCredential {
    Missing,
    ApiKey(AgentCredential),
    Invalid,
}

impl EffectiveKeyedProfile {
    /// Every keyed agent's profile, decided once at composition.
    pub(super) fn decide_all(
        config: &AgentsConfig,
        catalog: &CatalogSnapshot,
        packaged: bool,
    ) -> Vec<(AgentId, Self)> {
        vendors::ids()
            .filter_map(keyed)
            .map(|spec| {
                let captured = (!packaged)
                    .then(|| std::env::var_os(spec.launch.variable))
                    .flatten();
                (
                    spec.agent,
                    Self::decide(spec.agent, config, catalog, packaged, captured),
                )
            })
            .collect()
    }

    pub(super) fn decide(
        agent: AgentId,
        config: &AgentsConfig,
        catalog: &CatalogSnapshot,
        packaged: bool,
        captured_environment: Option<OsString>,
    ) -> Self {
        let Some(spec) = keyed(agent) else {
            return Self::Absent;
        };
        if packaged {
            return Self::packaged(spec, config, catalog);
        }
        Self::standalone(spec, config, catalog, captured_environment)
    }

    fn packaged(spec: KeyedAgent, config: &AgentsConfig, catalog: &CatalogSnapshot) -> Self {
        let arguments = host_arguments(spec.agent);
        let runtime = match config.runtime(spec.agent) {
            Some(explicit) if explicit.args != arguments => {
                return Self::InvalidPolicy(format!(
                    "{} launched from this computer takes exactly the arguments {arguments:?}",
                    spec.descriptor.display_name
                ));
            }
            Some(explicit) => KeyedRuntimePolicy::from(explicit),
            None => KeyedRuntimePolicy {
                model: spec.launch.default_model.into(),
                tools_enabled: true,
                context_tokens: spec.launch.context_tokens,
                output_tokens: spec.launch.output_tokens,
                mock: false,
            },
        };
        Self::validated(
            spec,
            catalog,
            KeyedLaunchPolicy::Host { arguments },
            runtime,
            KeyedCredentialMode::ScopedStore,
        )
    }

    fn standalone(
        spec: KeyedAgent,
        config: &AgentsConfig,
        catalog: &CatalogSnapshot,
        captured_environment: Option<OsString>,
    ) -> Self {
        let Some(explicit) = config.runtime(spec.agent) else {
            return Self::Absent;
        };
        let credential = match captured_environment {
            None => CapturedKeyedCredential::Missing,
            Some(value) => match environment_credential(value) {
                Ok(credential) => CapturedKeyedCredential::ApiKey(credential),
                Err(()) => CapturedKeyedCredential::Invalid,
            },
        };
        Self::validated(
            spec,
            catalog,
            KeyedLaunchPolicy::Explicit {
                command: explicit.command.clone(),
                arguments: explicit.args.clone(),
            },
            KeyedRuntimePolicy::from(explicit),
            KeyedCredentialMode::CapturedEnvironment(credential),
        )
    }

    fn validated(
        spec: KeyedAgent,
        catalog: &CatalogSnapshot,
        launch: KeyedLaunchPolicy,
        runtime: KeyedRuntimePolicy,
        credential: KeyedCredentialMode,
    ) -> Self {
        let validation = runtime.runtime(
            ExecutableUseSnapshot::unmanaged(PathBuf::from("/nessa-keyed-agent-policy")),
            launch.arguments().to_vec(),
        );
        match agent::validate_keyed_policy(spec.agent, catalog, &validation) {
            Ok(validated) => Self::Configured(Box::new(KeyedProfile {
                spec,
                launch,
                runtime,
                credential,
                validated,
            })),
            Err(error) => Self::InvalidPolicy(error.to_string()),
        }
    }

    pub(super) fn configured(&self) -> Option<&KeyedProfile> {
        match self {
            Self::Configured(profile) => Some(profile),
            Self::InvalidPolicy(_) | Self::Absent => None,
        }
    }

    pub(super) fn invalid_reason(&self) -> Option<&str> {
        match self {
            Self::InvalidPolicy(reason) => Some(reason),
            Self::Configured(_) | Self::Absent => None,
        }
    }
}

impl KeyedProfile {
    pub(super) fn spec(&self) -> KeyedAgent {
        self.spec
    }

    pub(super) fn model_id(&self) -> &str {
        &self.runtime.model
    }

    pub(super) fn validated(&self) -> &ValidatedKeyedPolicy {
        &self.validated
    }

    pub(super) fn credential(&self) -> &KeyedCredentialMode {
        &self.credential
    }

    pub(super) fn runs_host_program(&self) -> bool {
        matches!(self.launch, KeyedLaunchPolicy::Host { .. })
    }

    pub(super) fn host_runtime(&self, command: ExecutableUseSnapshot) -> Option<AgentRuntime> {
        match &self.launch {
            KeyedLaunchPolicy::Host { arguments } => {
                Some(self.runtime.runtime(command, arguments.clone()))
            }
            KeyedLaunchPolicy::Explicit { .. } => None,
        }
    }

    /// The runtime of a profile that runs the agent's mock: it needs no
    /// installation and no credential, and its command is the mock's, which
    /// the provider builder finds on the agent's search path. Whether it runs
    /// is the agent's started launch source, never the profile's own flag.
    pub(super) fn mock_runtime(
        &self,
        started: crate::agents::application::StartedSource,
    ) -> Option<AgentRuntime> {
        let mock = self.spec.descriptor.mock_command?;
        (started != crate::agents::application::StartedSource::Default).then(|| {
            self.runtime.runtime(
                ExecutableUseSnapshot::unmanaged(PathBuf::from(mock)),
                self.launch.arguments().to_vec(),
            )
        })
    }

    pub(super) fn explicit_runtime(&self) -> Option<AgentRuntime> {
        match &self.launch {
            KeyedLaunchPolicy::Explicit { command, arguments } => {
                Some(self.runtime.runtime(command.clone(), arguments.clone()))
            }
            KeyedLaunchPolicy::Host { .. } => None,
        }
    }
}

impl KeyedLaunchPolicy {
    fn arguments(&self) -> &[String] {
        match self {
            Self::Host { arguments } | Self::Explicit { arguments, .. } => arguments,
        }
    }
}

impl KeyedRuntimePolicy {
    fn runtime(&self, command: ExecutableUseSnapshot, args: Vec<String>) -> AgentRuntime {
        AgentRuntime {
            command,
            staged_runtime: Vec::new(),
            args,
            model: self.model.clone(),
            tools_enabled: self.tools_enabled,
            mock: self.mock,
            context_tokens: self.context_tokens,
            output_tokens: self.output_tokens,
        }
    }
}

impl From<&AgentRuntime> for KeyedRuntimePolicy {
    fn from(runtime: &AgentRuntime) -> Self {
        Self {
            model: runtime.model.clone(),
            tools_enabled: runtime.tools_enabled,
            context_tokens: runtime.context_tokens,
            output_tokens: runtime.output_tokens,
            mock: runtime.mock,
        }
    }
}

fn environment_credential(value: OsString) -> Result<AgentCredential, ()> {
    AgentCredential::new(AgentCredentialKind::ApiKey, os_bytes(value)).map_err(|_| ())
}

fn os_bytes(value: OsString) -> Vec<u8> {
    value.as_os_str().as_bytes().to_vec()
}

pub(super) fn captured_credential_environment(
    credential: &CapturedKeyedCredential,
) -> Result<Option<OsString>, ProbeFailure> {
    match credential {
        CapturedKeyedCredential::Missing => Ok(None),
        CapturedKeyedCredential::ApiKey(credential) => {
            Ok(Some(OsString::from(credential.expose())))
        }
        CapturedKeyedCredential::Invalid => Err(ProbeFailure::Unanswered),
    }
}
