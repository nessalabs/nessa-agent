#![allow(clippy::disallowed_types)]
#![deny(missing_docs)]

use super::profile::OpencodeProfile;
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
    path::Path,
    sync::Arc,
};
use tokio::process::Command;

/// What an Opencode session launched by this binding is allowed to do, as the
/// `OPENCODE_PERMISSION` value its process is started with.
///
/// The mode's name is not the policy. `build` leaves `edit`, `bash`,
/// `webfetch`, `task` and every MCP tool at the global default of `allow`, so
/// a session bounded by nothing but the mode would act without asking anyone.
/// This is the bound instead, and it is a launch-time one: Opencode merges
/// `OPENCODE_PERMISSION` into the top-level `permission` config, and merges
/// *that* after the built-in rules of whichever agent is selected, so it
/// outranks both the defaults and the mode.
///
/// Reading and searching are allowed. Changing a file, running a command,
/// fetching a page and reaching outside the workspace are `ask`: Opencode sends
/// `session/request_permission` with what it is about to do, and does nothing
/// until Nessa answers. The policy is the same in Ask and in Full access, so a
/// conversation changes between them without a new process: a person answers in
/// Ask, and the preset does in Full. Observed with the pinned binary in
/// `opencode_live_boundary.py`'s `acting-review` mode.
///
/// The rest is denied, by a deny-first rule rather than a list, because a list
/// cannot name the MCP tools: those are whatever the servers handed over at
/// `session/new` expose, so only `"*"` reaches them. They are not `ask`
/// because Opencode asks about an MCP tool with empty arguments and sends the
/// real ones only after the answer, so nobody could see what they allow. `task`
/// is not `ask` either: a subagent's own asks are never sent over ACP, so a
/// subagent that wants to act waits for ever.
///
/// One more `ask` is a read. Opencode checks its MCP resource tools
/// (`list_mcp_resources`, `read_mcp_resource`) under `read` with the pattern
/// `mcp:<server>:<uri>`, and the permission request it sends names that server
/// and URI. Opencode takes the last rule that matches, so `mcp:*` sits before
/// the environment-file denials and they still win for a URI that ends in
/// `.env`; `mcp:*.env.example` comes after the file-read exception so it does
/// not let a resource skip the ask. Observed in the same file's
/// `resource-review` mode.
///
/// # What this does not cover
///
/// Stated rather than implied, because a bound believed to be wider than it is
/// is worse than a narrow one.
///
/// **The environment-file denial is not a secrets boundary.** `read` is asked
/// for permission with the *path* it is about, so denying `*.env` there works.
/// `grep` is asked with the *regular expression* instead, and Opencode runs
/// ripgrep with `--hidden` unconditionally, so an allowed `grep` returns
/// matches from the very files `read` refuses to open. The `read` rules are
/// kept because they still stop the direct path, and they are not claimed to
/// be more than that. `lsp` is allowed on the same footing and has the same
/// shape — its permission carries no path either — and it is inert today only
/// because the tool is registered behind an experimental flag this launch does
/// not set. It is allowed because a coding session wants it if it ever
/// ships, not because it is bounded.
///
/// **Custom tools are not subject to permissions at all.** Opencode loads
/// `{tool,tools}/*.{js,ts}` from every config directory and calls their
/// `execute` with no permission evaluation of any kind. `"*"` does not reach
/// them because nothing asks. There is no pinned switch for this scan. This
/// binding instead gives each process a fresh private `HOME` and
/// `XDG_CONFIG_HOME`, removes every alternate config input, and disables project
/// config, so neither the checkout nor the person's global config can supply a
/// custom tool. `XDG_DATA_HOME` is private for the same reason and so the child
/// cannot acquire a second credential authority from the caller's `auth.json`.
///
/// Plugin-supplied tools took the same route and no longer do: `OPENCODE_PURE`
/// makes the external plugin list empty, so none is loaded, none of its tools
/// is registered, and none of its `tool.execute.before`, `auth` or `shell.env`
/// hooks runs — the last of which could otherwise rewrite the arguments of a
/// tool this policy did allow. Upstream's own word for it is "skip external
/// plugins entirely". Opencode's *default* plugins are left alone: those ship
/// inside the binary Nessa pinned and are part of the agent rather than
/// something a machine brings to it.
///
/// **An MCP server in config is started, not merely offered.** A top-level or
/// `agent.plan.permission` block can also outrank this policy. The same private
/// config boundary closes both paths: there is no global config to contribute
/// an MCP entry or a later permission rule. The private data root also excludes
/// the caller's `auth.json`; any admitted credential must arrive through the
/// caller-supplied process environment in [`AcpConfig`].
///
/// **A launch writes to the machine before any tool runs.** Two effects sit
/// outside permission evaluation entirely, so no policy reaches them and
/// nothing here records them. Every directory the config search returns is
/// created and given a `.gitignore`. Opencode then starts an asynchronous
/// in-process Arborist installation of `@opencode-ai/plugin` there, which may
/// write `node_modules`, a `package.json` and a lockfile and make registry
/// requests. It is an Effect fiber, not an OS-detached child, so process-group
/// cleanup bounds it. These writes land in the private process directory,
/// which is removed only after the process group is confirmed gone and is
/// retained when cleanup is uncertain. While the gateway is alive, shared ACP
/// cleanup owns and retries that release. A hard gateway-process exit can orphan
/// the private directory because Nessa has no durable process identity with
/// which a later gateway could prove every prior descendant gone; new launches
/// use fresh roots and never reclaim an uncertain one. Separately and earlier,
/// the binary creates seven directories of its own under the XDG roots and the
/// system temporary directory as its global module loads, before any
/// configuration is read at all. Lifecycle scripts are off upstream and a directory that cannot be
/// written is a no-op there, but neither of those is a switch and there is
/// none to set: `OPENCODE_PURE` empties the plugin list and does not touch
/// this path. Named because this section is where a reader finds out what a
/// launch costs, not because anything here can prevent it.
///
/// One rule is appended after this policy: Opencode gives every agent
/// `external_directory` access to its own `tool-output` directory unless the
/// agent already denies that exact path. Narrow and its own scratch space, so
/// it is left alone — but it does mean this policy is the last word among
/// the permission rules rather than the last rule merged.
pub(crate) const SESSION_POLICY: &str = r#"{"*":"deny","read":{"*":"allow","mcp:*":"ask","*.env":"deny","*.env.*":"deny","*.env.example":"allow","mcp:*.env.example":"ask"},"grep":"allow","glob":"allow","lsp":"allow","todowrite":"allow","edit":"ask","bash":"ask","webfetch":"ask","external_directory":"ask"}"#;

impl super::super::Opencode {
    /// Start a host-owned command under the same private-home and permission
    /// policy as local OpenCode. The host owns executable, credentials and its
    /// optional session database. The private home survives uncertain cleanup.
    ///
    /// # Errors
    /// Typed process-start failure from the supervised harness boundary.
    pub fn start_on_host(
        command: Command,
    ) -> Result<nessa_agent_ports::agent_execution::providers::HarnessProcess, AgentError> {
        crate::harness_process::SupervisedHarness::start_private(move |home| {
            let mut command = command;
            let database = command
                .as_std()
                .get_envs()
                .find_map(|(key, value)| {
                    (key == "OPENCODE_DB").then(|| value.map(std::ffi::OsStr::to_owned))
                })
                .flatten();
            Self::isolate_command(&mut command, home);
            if let Some(database) = database {
                command.env("OPENCODE_DB", database);
            }
            Ok(command)
        })
    }
    fn isolate_command(command: &mut Command, private_home: &Path) {
        command
            .env_remove("OPENCODE_CONFIG")
            .env_remove("OPENCODE_CONFIG_CONTENT")
            .env_remove("OPENCODE_CONFIG_DIR")
            .env_remove("OPENCODE_DB")
            .env("HOME", private_home)
            .env("XDG_CONFIG_HOME", private_home.join("config"))
            .env("XDG_CACHE_HOME", private_home.join("cache"))
            .env("XDG_STATE_HOME", private_home.join("state"))
            .env("XDG_DATA_HOME", private_home.join("data"))
            .env("OPENCODE_PERMISSION", SESSION_POLICY)
            .env("OPENCODE_DISABLE_PROJECT_CONFIG", "1")
            .env("OPENCODE_PURE", "1")
            .env("OPENCODE_DISABLE_MODELS_FETCH", "1")
            .env("OPENCODE_DISABLE_AUTOUPDATE", "1");
    }
}

/// Opencode brings its own tools, so what a session may do is decided by the
/// policy it is launched under rather than by a tool set the host withholds:
/// every session is launched under [`SESSION_POLICY`], which allows reading
/// and searching, asks before anything that acts, and denies what cannot be
/// reviewed. Configuring a binding with
/// tools disabled is refused rather than accepted as a text-only Opencode that
/// does not exist.
impl VendorWire for super::super::Opencode {
    type Profile = OpencodeProfile;
    type Facts = ();
    fn descriptor(_: &()) -> &'static AgentDescriptor {
        &nessa_types::agents::vendors::opencode::DESCRIPTOR
    }
    /// None: OpenCode model selection travels through ACP; launch credentials
    /// and policy are owned by the host.
    const LAUNCH_VARIABLES: &'static [&'static str] = &[];
    /// Only the harness's own default: it configures no sandbox of its own.
    const SANDBOX_PROFILES: SandboxProfiles = SandboxProfiles::HARNESS_DEFAULT;
    /// No system prompt, deliberately, and its refusal is the contract:
    /// Nessa has found no way to give Opencode instructions over ACP that it can
    /// show arrives.
    ///
    /// The other two profiles each have one and prove it. Claude carries the
    /// text in `_meta.systemPrompt`; Codex writes it into `CODEX_CONFIG` and has
    /// a test that reads it back out of the launched process. Opencode offers no
    /// equivalent that could be tested: `initialize` advertises no such
    /// capability, and while `session/new` accepts `instructions`,
    /// `systemPrompt` and `_meta.systemPrompt` without complaint, so does it
    /// accept `thisFieldIsNonsense` — the server ignores unknown parameters
    /// rather than rejecting them, so acceptance says nothing about delivery,
    /// and the one thing that would say is a model turn.
    ///
    /// Accepting one would drop the text in silence. It would also change the
    /// provider fingerprint, so editing a prompt that never arrived would
    /// invalidate restorable Opencode sessions for no effect on them. Refusing
    /// it makes composition unable to pass one by accident, which is the
    /// property worth having.
    ///
    /// What this costs: Opencode runs under its own default instructions, not
    /// Nessa's. The MCP servers are still handed over at `session/new`, but
    /// under `SESSION_POLICY` their tools are denied, so what is offered is a
    /// list Opencode can see and not call, and whose resources it reads only
    /// after that one read is allowed.
    const TAKES_INSTRUCTIONS: bool = false;
    const PRIVATE_HOME: bool = true;
    const DELETES_IN_CONTEXT: bool = false;
    const DELETED: ProviderSessionDeletion = ProviderSessionDeletion::Acknowledged;

    /// Opencode asks before everything that acts, in both presets: the person
    /// answers in Ask, and the preset in Full.
    fn approval_modes(_model_id: &str) -> &'static [ApprovalModeChoice] {
        const ASK: ApprovalModeChoice = ApprovalModeChoice {
            id: ApprovalMode::Ask,
            name: "Ask",
            description: "OpenCode asks before it runs a command, changes a file or opens a page.",
        };
        const FULL: ApprovalModeChoice = ApprovalModeChoice {
            id: ApprovalMode::Full,
            name: "Full access",
            description: "OpenCode acts without asking you. Nessa allows everything it asks for.",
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

    fn profile(binding: &AcpBinding<Self>, _hooks: LaunchHooks) -> OpencodeProfile {
        OpencodeProfile::new(binding.effective().model().model_id(), binding.preset())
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

    /// Every process gets a fresh private home, so no configuration, plugin or
    /// credential carries from one launch to the next; only the sessions do,
    /// in the SQLite database `sessions.sqlite3` in the agent's state
    /// directory, which OpenCode creates when it is missing and opens in WAL
    /// mode so several processes may share it. Without a state directory they
    /// live in that home and go with it.
    fn finish_command(
        binding: &AcpBinding<Self>,
        command: &mut Command,
        _allowed: bool,
        private_home: Option<&Path>,
    ) -> Result<(), AgentError> {
        if let Some(private_home) = private_home {
            Self::isolate_command(command, private_home);
        }
        if let Some(state) = binding.state_directory() {
            command.env("OPENCODE_DB", state.join("sessions.sqlite3"));
        }
        Ok(())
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
            "Opencode always runs its own tools; a text-only Opencode binding cannot be configured"
                .into(),
        ));
    }
    if model.key().provider()
        != ModelProvider::of(&nessa_types::agents::vendors::opencode::DESCRIPTOR)
    {
        return Err(AgentError::Configuration(
            "Opencode requires a model served through OpenCode Zen".into(),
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
            "selected model does not support tools".into(),
        ));
    }
    Ok(capabilities)
}

fn isolated_config(mut config: AcpConfig) -> AcpConfig {
    for key in [
        "HOME",
        "XDG_CONFIG_HOME",
        "XDG_CACHE_HOME",
        "XDG_STATE_HOME",
        "XDG_DATA_HOME",
        "OPENCODE_CONFIG",
        "OPENCODE_CONFIG_CONTENT",
        "OPENCODE_CONFIG_DIR",
        "OPENCODE_DB",
    ] {
        config.environment.remove(OsStr::new(key));
        config.runtime_environment.remove(OsStr::new(key));
        config.credential_environment.remove(OsStr::new(key));
    }
    config
}

#[cfg(test)]
#[path = "../../../../tests/acp/vendors/opencode/sessions/policy.rs"]
mod policy_tests;
