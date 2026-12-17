//! How Claude's harness is launched and checked, for the one ACP binding.

#![allow(clippy::disallowed_types)]
#![deny(missing_docs)]

use super::profile::ClaudeProfile;
use crate::application::agent_execution::agents::AgentError;
use crate::application::agent_execution::providers::{
    ApprovalModeChoice, HarnessHost, HarnessLaunch, ProviderSessionDeletion,
};
use crate::domain::agent_execution::leases::SandboxProfiles;
use crate::domain::common::value_objects::TokenLimits;
use crate::domain::effective_capabilities::value_objects::{
    BindingRestrictions, EffectiveCapabilities,
};
use crate::domain::model_metadata::entities::ModelMetadata;
use crate::domain::model_metadata::value_objects::{Modalities, ModelFeatures, ModelProvider};
use crate::infrastructure::acp::binding::{AcpBinding, LaunchHooks, VendorWire};
use crate::infrastructure::acp::sessions::{identity, AcpConfig};
use nessa_types::agents::AgentDescriptor;
use std::{collections::BTreeMap, ffi::OsString, path::Path, sync::Arc};
use tokio::process::Command;

impl VendorWire for super::super::Claude {
    type Profile = ClaudeProfile;
    type Facts = ();
    fn descriptor(_: &()) -> &'static AgentDescriptor {
        &nessa_types::agents::vendors::claude::DESCRIPTOR
    }
    const LAUNCH_VARIABLES: &'static [&'static str] = &[
        "ANTHROPIC_MODEL",
        "ANTHROPIC_CUSTOM_MODEL_OPTION",
        "CLAUDE_CODE_MAX_OUTPUT_TOKENS",
        "DISABLE_AUTOUPDATER",
        "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC",
    ];
    /// Only the harness's own default: it configures no sandbox of its own.
    const SANDBOX_PROFILES: SandboxProfiles = SandboxProfiles::HARNESS_DEFAULT;
    const TAKES_INSTRUCTIONS: bool = true;
    const PRIVATE_HOME: bool = false;
    const DELETES_IN_CONTEXT: bool = true;
    /// The adapter deletes the session file.
    const DELETED: ProviderSessionDeletion = ProviderSessionDeletion::Deleted;

    fn approval_modes(model_id: &str) -> &'static [ApprovalModeChoice] {
        super::profile::approval_modes(model_id)
    }

    fn prepare(config: AcpConfig) -> AcpConfig {
        config
    }

    /// Image input is offered only when composition supplied the bytes'
    /// source; the model's own metadata and the connected agent's advertised
    /// prompt capabilities narrow it further, and neither can widen it. An
    /// effort level is sent, fast mode is not. The ceilings deliberately
    /// exclude extended context and larger output modes: they are binding
    /// ceilings, not model facts.
    fn capabilities(
        _: &(),
        model: &ModelMetadata,
        limits: TokenLimits,
        tools_enabled: bool,
        image_input: bool,
    ) -> Result<EffectiveCapabilities, AgentError> {
        if model.key().provider() != ModelProvider::of(Self::descriptor(&())) {
            return Err(AgentError::Configuration(
                "Claude requires an Anthropic model".into(),
            ));
        }
        let text = Modalities::new(true, false, false).expect("text modality is nonempty");
        let input = Modalities::new(true, image_input, false).expect("text modality is nonempty");
        let restrictions = BindingRestrictions::new(
            ModelFeatures::new(input, text, tools_enabled, true, false),
            super::super::super::binding_limits(),
        );
        let capabilities = EffectiveCapabilities::new(model, restrictions, limits)
            .map_err(|e| AgentError::Configuration(e.to_string()))?;
        if tools_enabled && !capabilities.features().tool_use() {
            return Err(AgentError::Configuration(
                "selected model does not support tools".into(),
            ));
        }
        Ok(capabilities)
    }

    /// A process start reads the switch inside the profile; deletion keeps
    /// hooks off and names no key helper.
    fn profile(binding: &AcpBinding<Self>, hooks: LaunchHooks) -> ClaudeProfile {
        let profile = ClaudeProfile::new(
            binding.system_prompt().cloned(),
            binding.preset(),
            binding.effort(),
        );
        match hooks {
            LaunchHooks::Following(_) => profile
                .following(binding.native_hooks().clone())
                .with_api_key_helper(
                    binding
                        .host()
                        .and_then(|host| host.model_credential_helper()),
                ),
            LaunchHooks::Suppressed => profile.allowing_native_hooks(false),
        }
    }

    /// The model, its output budget, and no self-update or optional traffic.
    /// The budget is the smaller of the binding's ceiling and the one the
    /// account's own settings set.
    fn launch_environment(
        binding: &AcpBinding<Self>,
        _allowed: bool,
    ) -> BTreeMap<OsString, OsString> {
        let model = binding.effective().model().model_id();
        let output = output_budget(binding.config(), binding.effective().limits().max_output());
        [
            ("ANTHROPIC_MODEL", model.to_owned()),
            ("ANTHROPIC_CUSTOM_MODEL_OPTION", model.to_owned()),
            ("CLAUDE_CODE_MAX_OUTPUT_TOKENS", output.to_string()),
            ("DISABLE_AUTOUPDATER", "1".to_owned()),
            ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1".to_owned()),
        ]
        .into_iter()
        .inspect(|(key, _)| debug_assert!(Self::LAUNCH_VARIABLES.contains(key)))
        .map(|(key, value)| (key.into(), value.into()))
        .collect()
    }

    fn host_launch(
        binding: &AcpBinding<Self>,
        host: &Arc<dyn HarnessHost>,
        allowed: bool,
    ) -> HarnessLaunch {
        binding
            .config()
            .host_launch(host, Self::launch_environment(binding, allowed))
    }

    /// The account's own settings variables first, then the launch's own,
    /// which win.
    fn finish_command(
        binding: &AcpBinding<Self>,
        command: &mut Command,
        allowed: bool,
        _private_home: Option<&Path>,
    ) -> Result<(), AgentError> {
        command.envs(forwarded_environment(binding.config()));
        command.envs(Self::launch_environment(binding, allowed));
        Ok(())
    }

    /// Claude persists native context on its first prompt, not `session/new`,
    /// so an untouched context can be replaced without dropping admitted
    /// work; a used history still requires a successful native resume.
    fn restores_saved_context(has_invocations: bool) -> bool {
        has_invocations
    }

    /// Claude pins its output ceiling in the process environment. A live
    /// model control changes no launch setting, so only the input and model
    /// limits may differ while the native context stays attached.
    fn model_change_context(binding: &AcpBinding<Self>) -> Option<String> {
        Some(format!(
            "{}:output={}",
            identity::model_change_context(binding.config(), binding.system_prompt()),
            binding.effective().limits().max_output()
        ))
    }
}

const OUTPUT_BUDGET: &str = "CLAUDE_CODE_MAX_OUTPUT_TOKENS";
const LOADER_PREFIXES: &[&str] = &["LD_", "DYLD_", "NODE_"];

/// The smaller of `ceiling` and the output budget the account's own settings
/// set, when that is a whole number of tokens.
pub(crate) fn output_budget(config: &AcpConfig, ceiling: u32) -> u32 {
    settings_output_budget(config).map_or(ceiling, |own| own.min(ceiling))
}

fn settings_output_budget(config: &AcpConfig) -> Option<u32> {
    config
        .provider_settings
        .environment
        .get(std::ffi::OsStr::new(OUTPUT_BUDGET))?
        .to_str()?
        .trim()
        .parse()
        .ok()
        .filter(|budget| *budget > 0)
}

/// The account's own settings variables this launch passes on: every one
/// except the launch's own variables, a name the host's environment maps
/// already set, the names that choose the agent's folder, the dynamic loader's
/// and the adapter runtime's own variables, and, when the host keeps a
/// credential for this launch, every login variable.
pub(crate) fn forwarded_environment(config: &AcpConfig) -> BTreeMap<OsString, OsString> {
    let launch = &nessa_types::agents::vendors::claude::DESCRIPTOR.launch;
    let kept_credential = !config.credential_environment.is_empty();
    config
        .provider_settings
        .environment
        .iter()
        .filter(|(name, _)| {
            let owned = name.to_str().is_none_or(|name| {
                <super::super::Claude as VendorWire>::LAUNCH_VARIABLES.contains(&name)
                    || LOADER_PREFIXES
                        .iter()
                        .any(|prefix| name.starts_with(prefix))
                    || launch.inherited_environment.contains(&name)
                    || launch.account_home == Some(name)
                    || (kept_credential
                        && (launch.login_variables.contains(&name)
                            || launch.lease_login_variables.contains(&name)))
            });
            !owned
                && !config.environment.contains_key(*name)
                && !config.runtime_environment.contains_key(*name)
                && !config.credential_environment.contains_key(*name)
        })
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect()
}
