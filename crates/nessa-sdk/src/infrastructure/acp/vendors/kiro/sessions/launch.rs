#![allow(clippy::disallowed_types)]
#![deny(missing_docs)]

use super::profile::KiroProfile;
use crate::application::agent_execution::agents::AgentError;
use crate::application::agent_execution::providers::{
    ApprovalMode, ApprovalModeChoice, HarnessHost, HarnessLaunch, ProviderSessionDeletion,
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
use std::{
    collections::BTreeMap,
    ffi::{OsStr, OsString},
    path::{Path, PathBuf},
    sync::Arc,
};
use tokio::process::Command;

const INHERITED_SETTINGS: [&str; 9] = [
    "HOME",
    "XDG_CONFIG_HOME",
    "XDG_CACHE_HOME",
    "XDG_STATE_HOME",
    "XDG_DATA_HOME",
    "KIRO_HOME",
    "KIRO_DATA_DIR",
    "KIRO_DEFAULT_SETTINGS",
    "KIRO_DEFAULT_SETTINGS_SKIP_OWNER_CHECK",
];

impl super::super::Kiro {
    /// Start a host-owned command under the same private-home policy as a
    /// local Kiro. The host owns the executable and credentials.
    ///
    /// # Errors
    /// Typed process-start failure from the supervised harness boundary.
    pub fn start_on_host(
        command: Command,
    ) -> Result<crate::application::agent_execution::providers::HarnessProcess, AgentError> {
        crate::infrastructure::harness_process::SupervisedHarness::start_private(move |home| {
            let mut command = command;
            let state = command
                .as_std()
                .get_envs()
                .find_map(|(key, value)| (key == "KIRO_HOME").then(|| value.map(OsStr::to_owned)))
                .flatten()
                .map(PathBuf::from);
            Self::isolate_command(&mut command, home, state.as_deref(), None);
            command
        })
    }

    fn isolate_command(
        command: &mut Command,
        private_home: &Path,
        state_directory: Option<&Path>,
        sign_in_folder: Option<&Path>,
    ) {
        for key in INHERITED_SETTINGS {
            command.env_remove(key);
        }
        if let Some(folder) = sign_in_folder {
            if let Err(error) = link_sign_in(private_home, folder) {
                tracing::warn!(%error, "Kiro's login folder could not be handed to its process");
            }
        }
        let kiro_home =
            state_directory.map_or_else(|| private_home.join("kiro"), Path::to_path_buf);
        command
            .env("HOME", private_home)
            .env("XDG_CONFIG_HOME", private_home.join("config"))
            .env("XDG_CACHE_HOME", private_home.join("cache"))
            .env("XDG_STATE_HOME", private_home.join("state"))
            .env("XDG_DATA_HOME", private_home.join("data"))
            .env("KIRO_HOME", kiro_home)
            .env("KIRO_NO_AUTO_UPDATE", "1");
    }
}

/// A conversation's model, for this binding, is the Kiro agent it runs as
/// (`kiro_default`, `kiro_planner`, `kiro_guide`); each session selects it with
/// `session/set_mode` and is refused when Kiro does not offer it. Every
/// process starts in a private home of its own, so Kiro signs in from the
/// credential environment, or from the person's own login folder when the host
/// hands one (`AcpBinding::with_sign_in_folder`).
impl VendorWire for super::super::Kiro {
    type Profile = KiroProfile;
    const DESCRIPTOR: &'static AgentDescriptor = &nessa_types::agents::vendors::kiro::DESCRIPTOR;
    /// None: Kiro's agent travels through ACP, and its credentials and launch
    /// policy are owned by the host.
    const LAUNCH_VARIABLES: &'static [&'static str] = &[];
    /// Only the harness's own default: it configures no sandbox of its own.
    const SANDBOX_PROFILES: SandboxProfiles = SandboxProfiles::HARNESS_DEFAULT;
    const TAKES_INSTRUCTIONS: bool = false;
    const PRIVATE_HOME: bool = true;
    const DELETES_IN_CONTEXT: bool = false;
    const DELETED: ProviderSessionDeletion = ProviderSessionDeletion::Acknowledged;

    /// Ask alone: Kiro asks before every shell command and file write, and
    /// each ask is answered by Nessa's permission owner.
    fn approval_modes(_model_id: &str) -> &'static [ApprovalModeChoice] {
        const ASK: ApprovalModeChoice = ApprovalModeChoice {
            id: ApprovalMode::Ask,
            name: "Ask",
            description: "Kiro asks before it runs a command or changes a file.",
        };
        &[ASK]
    }

    fn prepare(config: AcpConfig) -> AcpConfig {
        isolated_config(config)
    }

    fn capabilities(
        model: &ModelMetadata,
        limits: TokenLimits,
        tools_enabled: bool,
        image_input: bool,
    ) -> Result<EffectiveCapabilities, AgentError> {
        capabilities(model, limits, tools_enabled, image_input)
    }

    fn profile(binding: &AcpBinding<Self>, _hooks: LaunchHooks) -> KiroProfile {
        KiroProfile::new(binding.effective().model().model_id())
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

    /// Kiro's own directory (`KIRO_HOME`: its sessions, and the agents and
    /// settings a person could add there) is the agent's state directory, so
    /// a session outlives the process that opened it; without one it lives in
    /// each process's private home and goes with it.
    fn finish_command(
        binding: &AcpBinding<Self>,
        command: &mut Command,
        _allowed: bool,
        private_home: Option<&Path>,
    ) {
        if let Some(private_home) = private_home {
            Self::isolate_command(
                command,
                private_home,
                binding.state_directory(),
                binding.sign_in_folder(),
            );
        }
    }

    fn restores_saved_context(_has_invocations: bool) -> bool {
        true
    }

    fn model_change_context(binding: &AcpBinding<Self>) -> Option<String> {
        Some(identity::model_change_context(binding.config(), None))
    }
}

fn capabilities(
    model: &ModelMetadata,
    limits: TokenLimits,
    tools_enabled: bool,
    image_input: bool,
) -> Result<EffectiveCapabilities, AgentError> {
    if !tools_enabled {
        return Err(AgentError::Unsupported(
            "Kiro always runs its own tools; a text-only Kiro binding cannot be configured".into(),
        ));
    }
    if model.key().provider() != ModelProvider::of(&nessa_types::agents::vendors::kiro::DESCRIPTOR)
    {
        return Err(AgentError::Configuration(
            "Kiro runs only the Kiro agents in the catalog".into(),
        ));
    }
    let text = Modalities::new(true, false, false).expect("text modality is nonempty");
    let input = Modalities::new(true, image_input, false).expect("text modality is nonempty");
    let restrictions = BindingRestrictions::new(
        ModelFeatures::new(input, text, true, false, false),
        TokenLimits::new(128_000, 32_000).expect("valid native profile ceilings"),
    );
    let capabilities = EffectiveCapabilities::new(model, restrictions, limits)
        .map_err(|error| AgentError::Configuration(error.to_string()))?;
    if !capabilities.features().tool_use() {
        return Err(AgentError::Configuration(
            "selected Kiro agent does not support tools".into(),
        ));
    }
    Ok(capabilities)
}

/// Where, inside a private home, `kiro-cli` reads its data folder: the
/// platform's local data folder under `HOME`, or the `XDG_DATA_HOME` this
/// launch sets where the platform obeys it.
fn private_sign_in_folder(private_home: &Path) -> PathBuf {
    let data = if cfg!(target_os = "macos") {
        private_home.join("Library").join("Application Support")
    } else {
        private_home.join("data")
    };
    data.join("kiro-cli")
}

/// Hand the person's login `folder` to a process in `private_home`, and
/// nothing else of their home.
fn link_sign_in(private_home: &Path, folder: &Path) -> std::io::Result<()> {
    let link = private_sign_in_folder(private_home);
    if let Some(parent) = link.parent() {
        std::fs::create_dir_all(parent)?;
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(folder, &link)
    }
    #[cfg(not(unix))]
    {
        let _ = (folder, link);
        Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
    }
}

fn isolated_config(mut config: AcpConfig) -> AcpConfig {
    for key in INHERITED_SETTINGS {
        config.environment.remove(OsStr::new(key));
        config.runtime_environment.remove(OsStr::new(key));
        config.credential_environment.remove(OsStr::new(key));
    }
    config
}

#[cfg(test)]
#[path = "../../../../../../tests/infrastructure/acp/vendors/kiro/sessions/launch.rs"]
mod tests;
