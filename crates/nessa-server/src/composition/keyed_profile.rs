//! Static policy for the agents that sign in with an API key Nessa keeps
//! (OpenCode and Kiro), shared by selection, readiness, and provider creation.
//!
//! ```text
//! desktop/standalone inputs ─▶ EffectiveKeyedProfile (one per keyed agent)
//!                                  ├─▶ configured/default + image limits
//!                                  └─▶ fresh launch/credential observation
//! ```
//!
//! Arrows mean composition decisions. The profile contains no managed launch:
//! each readiness or cold-open call resolves the current exact-pin snapshot.

use std::os::unix::ffi::OsStrExt;
use std::{ffi::OsString, path::PathBuf};

use nessa_sdk::application::agent_execution::providers::ExecutableUseSnapshot;

use super::{
    agent::{self, AgentRuntime, AgentsConfig, ValidatedKeyedPolicy},
    installed_launch::{installed_arguments, supports_installed_launch},
};
use crate::agents::application::{AgentCredential, AgentCredentialKind, ProbeFailure};
use nessa_agent_install::domain::HostPlatform;
use nessa_protocol::agents::AgentId;

/// What differs between the keyed agents. Everything else about them is the
/// same path.
pub(super) struct KeyedAgent {
    pub(super) agent: AgentId,
    pub(super) name: &'static str,
    default_model: &'static str,
    pub(super) credential_variable: &'static str,
    context_tokens: u32,
    output_tokens: u32,
    pub(super) model_per_conversation: bool,
}

pub(super) const KEYED_AGENTS: [KeyedAgent; 2] = [
    KeyedAgent {
        agent: AgentId::Opencode,
        name: "OpenCode",
        default_model: "opencode/minimax-m3",
        credential_variable: "OPENCODE_API_KEY",
        context_tokens: 100_000,
        output_tokens: 4096,
        model_per_conversation: false,
    },
    KeyedAgent {
        agent: AgentId::Kiro,
        name: "Kiro",
        default_model: "kiro_default",
        credential_variable: "KIRO_API_KEY",
        context_tokens: 120_000,
        output_tokens: 8192,
        model_per_conversation: true,
    },
];

pub(super) fn keyed(agent: AgentId) -> Option<&'static KeyedAgent> {
    KEYED_AGENTS.iter().find(|keyed| keyed.agent == agent)
}

pub(super) fn is_keyed(agent: AgentId) -> bool {
    keyed(agent).is_some()
}

/// The one static answer composition uses for every decision about one keyed
/// agent.
pub(super) enum EffectiveKeyedProfile {
    Configured(Box<KeyedProfile>),
    UnsupportedHost,
    InvalidPolicy(String),
    Absent,
}

pub(super) struct KeyedProfile {
    spec: &'static KeyedAgent,
    launch: KeyedLaunchPolicy,
    runtime: KeyedRuntimePolicy,
    credential: KeyedCredentialMode,
    validated: ValidatedKeyedPolicy,
}

enum KeyedLaunchPolicy {
    ManagedCurrentPin {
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
        packaged: bool,
        host: &HostPlatform,
    ) -> Vec<(AgentId, Self)> {
        KEYED_AGENTS
            .iter()
            .map(|spec| {
                let captured = (!packaged)
                    .then(|| std::env::var_os(spec.credential_variable))
                    .flatten();
                (
                    spec.agent,
                    Self::decide(spec.agent, config, packaged, host, captured),
                )
            })
            .collect()
    }

    pub(super) fn decide(
        agent: AgentId,
        config: &AgentsConfig,
        packaged: bool,
        host: &HostPlatform,
        captured_environment: Option<OsString>,
    ) -> Self {
        let Some(spec) = keyed(agent) else {
            return Self::Absent;
        };
        if packaged {
            return match supports_installed_launch(agent, host) {
                Ok(false) => Self::UnsupportedHost,
                Err(error) => Self::InvalidPolicy(error.to_string()),
                Ok(true) => Self::packaged(spec, config),
            };
        }
        Self::standalone(spec, config, captured_environment)
    }

    fn packaged(spec: &'static KeyedAgent, config: &AgentsConfig) -> Self {
        let arguments = installed_arguments(spec.agent);
        let runtime = match config.runtime(spec.agent) {
            Some(explicit) if explicit.args != arguments => {
                return Self::InvalidPolicy(format!(
                    "managed {} arguments must be exactly {arguments:?}",
                    spec.name
                ));
            }
            Some(explicit) => KeyedRuntimePolicy::from(explicit),
            None => KeyedRuntimePolicy {
                model: spec.default_model.into(),
                tools_enabled: true,
                context_tokens: spec.context_tokens,
                output_tokens: spec.output_tokens,
            },
        };
        Self::validated(
            spec,
            config,
            KeyedLaunchPolicy::ManagedCurrentPin { arguments },
            runtime,
            KeyedCredentialMode::ScopedStore,
        )
    }

    fn standalone(
        spec: &'static KeyedAgent,
        config: &AgentsConfig,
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
            config,
            KeyedLaunchPolicy::Explicit {
                command: explicit.command.clone(),
                arguments: explicit.args.clone(),
            },
            KeyedRuntimePolicy::from(explicit),
            KeyedCredentialMode::CapturedEnvironment(credential),
        )
    }

    fn validated(
        spec: &'static KeyedAgent,
        config: &AgentsConfig,
        launch: KeyedLaunchPolicy,
        runtime: KeyedRuntimePolicy,
        credential: KeyedCredentialMode,
    ) -> Self {
        let validation = runtime.runtime(
            ExecutableUseSnapshot::unmanaged(PathBuf::from("/nessa-keyed-agent-policy")),
            launch.arguments().to_vec(),
        );
        match agent::validate_keyed_policy(spec.agent, config, &validation) {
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
            Self::UnsupportedHost | Self::InvalidPolicy(_) | Self::Absent => None,
        }
    }

    pub(super) fn invalid_reason(&self) -> Option<&str> {
        match self {
            Self::InvalidPolicy(reason) => Some(reason),
            Self::Configured(_) | Self::UnsupportedHost | Self::Absent => None,
        }
    }
}

impl KeyedProfile {
    pub(super) fn spec(&self) -> &'static KeyedAgent {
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

    pub(super) fn managed(&self) -> bool {
        matches!(self.launch, KeyedLaunchPolicy::ManagedCurrentPin { .. })
    }

    pub(super) fn managed_runtime(&self, command: ExecutableUseSnapshot) -> Option<AgentRuntime> {
        match &self.launch {
            KeyedLaunchPolicy::ManagedCurrentPin { arguments } => {
                Some(self.runtime.runtime(command, arguments.clone()))
            }
            KeyedLaunchPolicy::Explicit { .. } => None,
        }
    }

    pub(super) fn explicit_runtime(&self) -> Option<AgentRuntime> {
        match &self.launch {
            KeyedLaunchPolicy::Explicit { command, arguments } => {
                Some(self.runtime.runtime(command.clone(), arguments.clone()))
            }
            KeyedLaunchPolicy::ManagedCurrentPin { .. } => None,
        }
    }
}

impl KeyedLaunchPolicy {
    fn arguments(&self) -> &[String] {
        match self {
            Self::ManagedCurrentPin { arguments } | Self::Explicit { arguments, .. } => arguments,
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
