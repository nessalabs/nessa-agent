//! How Antigravity is started: `agy acp` with the person's own home, so `agy`
//! finds its own login, and nothing added to its environment or command.
#![allow(clippy::disallowed_types)]

use super::*;
use tokio::process::Command;

impl VendorWire for Antigravity {
    type Profile = AntigravityProfile;
    type Facts = ();
    fn descriptor(_: &()) -> &'static AgentDescriptor {
        &nessa_types::agents::vendors::antigravity::DESCRIPTOR
    }
    const LAUNCH_VARIABLES: &'static [&'static str] = &[];
    const SANDBOX_PROFILES: SandboxProfiles = SandboxProfiles::HARNESS_DEFAULT;
    const TAKES_INSTRUCTIONS: bool = false;
    const PRIVATE_HOME: bool = false;
    const DELETES_IN_CONTEXT: bool = false;
    const DELETED: ProviderSessionDeletion = ProviderSessionDeletion::Acknowledged;

    fn approval_modes(_model_id: &str) -> &'static [ApprovalModeChoice] {
        &[ASK, AUTO, FULL]
    }

    fn prepare(config: AcpConfig) -> AcpConfig {
        config
    }

    fn capabilities(
        _: &(),
        model: &ModelMetadata,
        limits: TokenLimits,
        tools_enabled: bool,
        image_input: bool,
    ) -> Result<EffectiveCapabilities, AgentError> {
        if !tools_enabled {
            return Err(AgentError::Unsupported(
                "Antigravity always runs its own tools; a text-only binding cannot be configured"
                    .into(),
            ));
        }
        if model.key().provider() != ModelProvider::of(Self::descriptor(&())) {
            return Err(AgentError::Configuration(
                "Antigravity runs only the Gemini models in the catalog".into(),
            ));
        }
        let text = Modalities::new(true, false, false).expect("text modality is nonempty");
        let input = Modalities::new(true, image_input, false).expect("text modality is nonempty");
        let restrictions = BindingRestrictions::new(
            ModelFeatures::new(input, text, true, true, false),
            TokenLimits::new(1_048_576, 65_536).expect("valid Antigravity ceilings"),
        );
        EffectiveCapabilities::new(model, restrictions, limits)
            .map_err(|error| AgentError::Configuration(error.to_string()))
    }

    fn profile(binding: &AcpBinding<Self>, _hooks: LaunchHooks) -> AntigravityProfile {
        AntigravityProfile {
            model: binding.effective().model().model_id().to_owned(),
            approval_mode: binding.preset(),
            effort_level: binding.effort(),
            servers: Arc::new([]),
            plan: None,
            usage: binding
                .host()
                .is_none()
                .then(|| Arc::new(usage::AgyUsage::new(binding.config()))),
            tools: std::collections::HashMap::new(),
        }
    }

    fn launch_environment(
        _binding: &AcpBinding<Self>,
        _allowed: bool,
    ) -> BTreeMap<OsString, OsString> {
        BTreeMap::new()
    }

    fn host_launch(
        _binding: &AcpBinding<Self>,
        _host: &Arc<dyn HarnessHost>,
        _allowed: bool,
    ) -> HarnessLaunch {
        HarnessLaunch::default()
    }

    fn finish_command(
        _binding: &AcpBinding<Self>,
        _command: &mut Command,
        _allowed: bool,
        _private_home: Option<&Path>,
    ) -> Result<(), AgentError> {
        Ok(())
    }

    fn restores_saved_context(_has_invocations: bool) -> bool {
        true
    }

    fn model_change_context(binding: &AcpBinding<Self>) -> Option<String> {
        Some(identity::model_change_context(binding.config(), None))
    }
}
