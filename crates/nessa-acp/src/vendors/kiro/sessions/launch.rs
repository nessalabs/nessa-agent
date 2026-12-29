#![allow(clippy::disallowed_types)]
#![deny(missing_docs)]

use super::profile::KiroProfile;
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
    ApprovalMode, ApprovalModeChoice, HarnessHost, HarnessLaunch, ProviderSessionDeletion,
};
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
    ) -> Result<nessa_agent_ports::agent_execution::providers::HarnessProcess, AgentError> {
        crate::harness_process::SupervisedHarness::start_private(move |home| {
            let mut command = command;
            let state = command
                .as_std()
                .get_envs()
                .find_map(|(key, value)| (key == "KIRO_HOME").then(|| value.map(OsStr::to_owned)))
                .flatten()
                .map(PathBuf::from);
            Self::isolate_command(&mut command, home, state.as_deref(), None)?;
            Ok(command)
        })
    }

    /// # Errors
    /// [`AgentError::Configuration`] when the login folder handed cannot be
    /// linked into `private_home`: Kiro would start signed out although its
    /// readiness read the login, so the start fails with that cause instead.
    fn isolate_command(
        command: &mut Command,
        private_home: &Path,
        state_directory: Option<&Path>,
        sign_in_folder: Option<&Path>,
    ) -> Result<(), AgentError> {
        for key in INHERITED_SETTINGS {
            command.env_remove(key);
        }
        if let Some(folder) = sign_in_folder {
            link_sign_in(private_home, folder).map_err(|error| {
                AgentError::Configuration(format!(
                    "Kiro's login folder could not be linked into its private home: {error}"
                ))
            })?;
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
        Ok(())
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
    type Facts = ();
    fn descriptor(_: &()) -> &'static AgentDescriptor {
        &nessa_types::agents::vendors::kiro::DESCRIPTOR
    }
    /// None: Kiro's agent travels through ACP, and its credentials and launch
    /// policy are owned by the host.
    const LAUNCH_VARIABLES: &'static [&'static str] = &[];
    /// Only the harness's own default: it configures no sandbox of its own.
    const SANDBOX_PROFILES: SandboxProfiles = SandboxProfiles::HARNESS_DEFAULT;
    const TAKES_INSTRUCTIONS: bool = false;
    const PRIVATE_HOME: bool = true;
    const DELETES_IN_CONTEXT: bool = false;
    const DELETED: ProviderSessionDeletion = ProviderSessionDeletion::Acknowledged;

    /// Kiro asks before every shell command and file write, and each ask is
    /// answered by Nessa's permission owner: by the person in Ask, by the
    /// preset in Full.
    fn approval_modes(_model_id: &str) -> &'static [ApprovalModeChoice] {
        const ASK: ApprovalModeChoice = ApprovalModeChoice {
            id: ApprovalMode::Ask,
            name: "Ask",
            description: "Kiro asks before it runs a command or changes a file.",
        };
        const FULL: ApprovalModeChoice = ApprovalModeChoice {
            id: ApprovalMode::Full,
            name: "Full access",
            description: "Kiro acts without asking you. Nessa allows everything it asks for.",
        };
        &[ASK, FULL]
    }

    fn prepare(config: AcpConfig) -> AcpConfig {
        isolated_config(config)
    }

    fn capabilities(
        _: &(),
        model: &ModelMetadata,
        limits: TokenLimits,
        tools_enabled: bool,
        image_input: bool,
    ) -> Result<EffectiveCapabilities, AgentError> {
        capabilities(model, limits, tools_enabled, image_input)
    }

    fn profile(binding: &AcpBinding<Self>, _hooks: LaunchHooks) -> KiroProfile {
        KiroProfile::new(binding.effective().model().model_id(), binding.preset())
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
    ) -> Result<(), AgentError> {
        match private_home {
            Some(private_home) => Self::isolate_command(
                command,
                private_home,
                binding.state_directory(),
                binding.sign_in_folder(),
            ),
            None => Ok(()),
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

/// Where `kiro-cli` keeps its data folder, and so the login `kiro-cli login`
/// makes, under `environment`: the platform's local data folder beneath its
/// `HOME`, or `XDG_DATA_HOME` where the platform obeys it. `None` without an
/// absolute home. The one rule of that place: the host finds the person's
/// login with it, and each launch links that login into its private home.
pub fn data_folder(environment: &BTreeMap<OsString, OsString>) -> Option<PathBuf> {
    let home = environment.get(OsStr::new("HOME")).map(PathBuf::from);
    let data = if cfg!(target_os = "macos") {
        home?.join("Library").join("Application Support")
    } else {
        match environment.get(OsStr::new("XDG_DATA_HOME")) {
            Some(data) if !data.is_empty() => PathBuf::from(data),
            _ => home?.join(".local").join("share"),
        }
    };
    data.is_absolute().then(|| data.join("kiro-cli"))
}

/// `environment` as Kiro is asked about its login: none of the settings a
/// launch replaces with its own, and no update of itself while it answers.
/// `HOME` and `XDG_DATA_HOME` stay, so it reads the person's own login.
#[must_use]
pub fn login_environment(
    environment: &BTreeMap<OsString, OsString>,
) -> BTreeMap<OsString, OsString> {
    let mut asked = environment.clone();
    for key in INHERITED_SETTINGS {
        if key != "HOME" && key != "XDG_DATA_HOME" {
            asked.remove(OsStr::new(key));
        }
    }
    asked.insert("KIRO_NO_AUTO_UPDATE".into(), "1".into());
    asked
}

/// Where, inside a private home, `kiro-cli` reads its data folder, under the
/// environment [`super::super::super::Kiro::isolate_command`] gives it.
fn private_sign_in_folder(private_home: &Path) -> Option<PathBuf> {
    data_folder(&BTreeMap::from([
        (OsString::from("HOME"), private_home.as_os_str().to_owned()),
        (
            OsString::from("XDG_DATA_HOME"),
            private_home.join("data").into_os_string(),
        ),
    ]))
}

/// Hand the person's login `folder` to a process in `private_home`, and
/// nothing else of their home.
fn link_sign_in(private_home: &Path, folder: &Path) -> std::io::Result<()> {
    let link = private_sign_in_folder(private_home)
        .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::InvalidInput))?;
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
#[path = "../../../../tests/acp/vendors/kiro/sessions/launch.rs"]
mod tests;
