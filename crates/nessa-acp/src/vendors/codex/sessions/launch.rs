//! How Codex's harness is launched and checked, for the one ACP binding.

#![allow(clippy::disallowed_types)]
#![deny(missing_docs)]

use super::profile::{native_mode, CodexProfile};
use crate::binding::{AcpBinding, LaunchHooks, VendorWire};
use crate::sessions::{identity, AcpConfig};
use nessa_agent_domain::agent_execution::leases::SandboxProfiles;
use nessa_agent_domain::common::value_objects::TokenLimits;
use nessa_agent_domain::effective_capabilities::value_objects::{
    BindingRestrictions, EffectiveCapabilities,
};
use nessa_agent_domain::model_metadata::entities::ModelMetadata;
use nessa_agent_domain::model_metadata::value_objects::{Modalities, ModelFeatures, ModelProvider};
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::providers::{
    ApprovalModeChoice, HarnessHost, HarnessLaunch, ProviderSessionDeletion,
};
use nessa_types::agents::AgentDescriptor;
use serde_json::json;
use std::{collections::BTreeMap, ffi::OsString, path::Path, sync::Arc};
use tokio::process::Command;

/// Codex runs its own shell and patch tools inside a sandbox of its own and
/// offers no way for a client to remove them. This binding therefore opens
/// every session in Codex's least permissive preset, in which anything
/// leaving the workspace sandbox — a command outside it, a file outside it,
/// the network — is asked for and answered through Nessa's permission owner.
/// Work Codex does inside that sandbox is observed and audited, not reviewed
/// beforehand. Configuring a binding with tools disabled is refused rather
/// than accepted as a text-only Codex that does not exist.
///
/// By default every launch also requests Codex's user-configured hooks and
/// its legacy notify command off (`features.hooks` false, `notify` empty).
/// A launch whose switch is on omits both keys and so does not make that
/// request. The request does not outrank legacy managed configuration, and
/// ACP cannot show the effective setting, so a negotiated session reports
/// native hook suppression as unsupported.
impl VendorWire for super::super::Codex {
    type Profile = CodexProfile;
    type Facts = ();
    fn descriptor(_: &()) -> &'static AgentDescriptor {
        &nessa_types::agents::vendors::codex::DESCRIPTOR
    }
    const LAUNCH_VARIABLES: &'static [&'static str] =
        &["CODEX_CONFIG", "INITIAL_AGENT_MODE", "NO_BROWSER"];
    /// Only the harness's own default: it configures no sandbox of its own.
    const SANDBOX_PROFILES: SandboxProfiles = SandboxProfiles::HARNESS_DEFAULT;
    const TAKES_INSTRUCTIONS: bool = true;
    const PRIVATE_HOME: bool = false;
    const DELETES_IN_CONTEXT: bool = true;
    /// Codex archives the thread.
    const DELETED: ProviderSessionDeletion = ProviderSessionDeletion::Archived;

    fn approval_modes(model_id: &str) -> &'static [ApprovalModeChoice] {
        super::profile::approval_modes(model_id)
    }

    fn prepare(config: AcpConfig) -> AcpConfig {
        config
    }

    /// An effort level is sent, fast mode is not. The ceilings are binding
    /// ceilings, not model or Codex facts: Codex owns its own context window
    /// and compacts it without telling Nessa, and takes no per-turn output
    /// limit through ACP, so these bound what this binding admits rather than
    /// what the provider does.
    fn capabilities(
        _: &(),
        model: &ModelMetadata,
        limits: TokenLimits,
        tools_enabled: bool,
        image_input: bool,
    ) -> Result<EffectiveCapabilities, AgentError> {
        if !tools_enabled {
            return Err(AgentError::Unsupported(
                "Codex always runs its own tools; a text-only Codex binding cannot be configured"
                    .into(),
            ));
        }
        if model.key().provider() != ModelProvider::of(Self::descriptor(&())) {
            return Err(AgentError::Configuration(
                "Codex requires an OpenAI model".into(),
            ));
        }
        let text = Modalities::new(true, false, false).expect("text modality is nonempty");
        let input =
            Modalities::new(true, image_input, false).expect("text input modality is nonempty");
        let restrictions = BindingRestrictions::new(
            ModelFeatures::new(input, text, true, true, false),
            super::super::super::bundled_limits(),
        );
        let capabilities = EffectiveCapabilities::new(model, restrictions, limits)
            .map_err(|e| AgentError::Configuration(e.to_string()))?;
        if !capabilities.features().tool_use() {
            return Err(AgentError::Configuration(
                "selected model does not support tools".into(),
            ));
        }
        Ok(capabilities)
    }

    /// A process start reads the switch once and writes it to the cell the
    /// process launch reads, so the profile and `CODEX_CONFIG` cannot
    /// diverge; deletion keeps hooks off.
    fn profile(binding: &AcpBinding<Self>, hooks: LaunchHooks) -> CodexProfile {
        let profile = CodexProfile::new(
            binding.effective().model().model_id(),
            binding.config().provider_settings.model_ids.clone(),
            binding.preset(),
            binding.effort(),
        );
        match hooks {
            LaunchHooks::Following(launch) => {
                profile.following(binding.native_hooks().clone(), launch)
            }
            LaunchHooks::Suppressed => profile.allowing_native_hooks(false),
        }
    }

    /// Its session configuration, the preset it starts in, and no browser
    /// sign-in. The preset is the one every session is then explicitly
    /// selected into, so a session is never briefly open in a more permissive
    /// one; a gateway process has no browser and nobody watching it.
    fn launch_environment(
        binding: &AcpBinding<Self>,
        allowed: bool,
    ) -> BTreeMap<OsString, OsString> {
        [
            ("CODEX_CONFIG", session_config(binding, allowed)),
            (
                "INITIAL_AGENT_MODE",
                native_mode(binding.preset()).to_owned(),
            ),
            ("NO_BROWSER", "1".to_owned()),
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

    fn finish_command(
        binding: &AcpBinding<Self>,
        command: &mut Command,
        allowed: bool,
        _private_home: Option<&Path>,
    ) -> Result<(), AgentError> {
        command.envs(Self::launch_environment(binding, allowed));
        Ok(())
    }

    fn restores_saved_context(_has_invocations: bool) -> bool {
        true
    }

    fn model_change_context(binding: &AcpBinding<Self>) -> Option<String> {
        Some(identity::model_change_context(
            binding.config(),
            binding.system_prompt(),
        ))
    }
}

/// The Codex session configuration a launch carries in `CODEX_CONFIG`.
///
/// Codex reads its session configuration from its own config file and this
/// variable, not from the ACP session request. The pinned adapter parses it
/// as JSON and sends it as the `thread/start` config override, which the
/// pinned loader applies as a session layer. The model and the instructions
/// are supplied here and the model is read back over the protocol. Unless
/// `allowed`, `features.hooks` is false (ordinary configured handlers stop;
/// provider builtin cleanup is a separate path) and `notify` is empty (legacy
/// notify is built independently of the feature bit). Those keys are not read
/// back: legacy managed configuration and MDM are applied after the session
/// layer, and ACP exposes no effective value.
fn session_config(binding: &AcpBinding<super::super::Codex>, allowed: bool) -> String {
    let mut config = json!({
        "model": binding
            .config()
            .provider_settings
            .model_id(binding.effective().model().model_id()),
    });
    if !allowed {
        config["features"] = json!({"hooks": false});
        config["notify"] = json!([]);
    }
    if binding.config().provider_settings.hides_own_skills {
        config["skills"] = json!({"include_instructions": false});
    }
    if let Some(prompt) = binding.system_prompt() {
        config["instructions"] = json!(prompt.text().as_str());
    }
    config.to_string()
}
