use super::launch::LaunchFacts;
use super::{AccountKind, AgentDescriptor, AgentId, Credential};
use std::sync::{Mutex, PoisonError};

/// The most arguments a catalog agent's program is given.
pub const MAX_ARGUMENTS: usize = 8;
/// The longest argument a catalog agent's program is given, in bytes.
pub const MAX_ARGUMENT_BYTES: usize = 128;
/// The longest text field of a catalog agent entry, in bytes.
pub const MAX_TEXT_BYTES: usize = 128;
/// The most context an enablement records for a catalog agent's turns.
pub const ENABLED_CONTEXT_TOKENS: u32 = 200_000;
/// The most output an enablement records for a catalog agent's turns.
pub const ENABLED_OUTPUT_TOKENS: u32 = 64_000;

/// What the catalog says about one `standard-acp` agent, already validated.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct StandardAcpEntry {
    /// The agent's name.
    pub name: AgentId,
    /// The name a person reads.
    pub display_name: String,
    /// The basename of the program the host runs for it.
    pub program: String,
    /// What that program is handed.
    pub arguments: Vec<String>,
    /// The name `initialize` must report in `agentInfo.name`.
    pub harness: String,
    /// The catalog model a new conversation starts on.
    pub default_model: String,
    /// The context window an enablement records: the default model's, at most
    /// [`ENABLED_CONTEXT_TOKENS`].
    pub context_tokens: u32,
    /// The output an enablement records: the default model's, at most
    /// [`ENABLED_OUTPUT_TOKENS`].
    pub output_tokens: u32,
    /// The command a person types in a terminal to sign it in, shown only.
    pub terminal_sign_in: String,
    /// Whether first-run setup offers it.
    pub offered_at_setup: bool,
    /// The id of the logo a client draws for it.
    pub mark: Option<String>,
    /// The sha256 of its program, arguments and runtime rules (as the layer
    /// gives them, before any override tightening), which enablement records.
    pub launch_digest: String,
}

/// The model and limits an admin's enablement recorded for a catalog agent:
/// configured values from then on, whatever the catalog later says.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct EnabledLaunch {
    /// The launch digest the admin enabled.
    pub launch_digest: String,
    /// The model a conversation starts on.
    pub model: String,
    /// The context window a turn may use.
    pub context_tokens: u32,
    /// The output a turn may reserve.
    pub output_tokens: u32,
}

/// One `standard-acp` agent a snapshot holds, with this host's enablement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StandardAcpFacts {
    entry: StandardAcpEntry,
    enabled: Option<EnabledLaunch>,
    descriptor: &'static AgentDescriptor,
}

impl StandardAcpFacts {
    /// The facts of `entry`, enabled on this host as `enabled` says; `None`
    /// once this process has held [`MAX_DESCRIPTORS`] distinct entries.
    pub fn new(entry: StandardAcpEntry, enabled: Option<EnabledLaunch>) -> Option<Self> {
        let descriptor = interned(&entry)?;
        Some(Self {
            entry,
            enabled,
            descriptor,
        })
    }

    /// What the catalog says.
    pub fn entry(&self) -> &StandardAcpEntry {
        &self.entry
    }

    /// The enablement recorded for the entry's current launch digest, when an
    /// admin enabled exactly it on this host.
    pub fn enabled(&self) -> Option<&EnabledLaunch> {
        self.enabled
            .as_ref()
            .filter(|enabled| enabled.launch_digest == self.entry.launch_digest)
    }

    /// What enabling the entry now records.
    pub fn enabling(&self) -> EnabledLaunch {
        EnabledLaunch {
            launch_digest: self.entry.launch_digest.clone(),
            model: self.entry.default_model.clone(),
            context_tokens: self.entry.context_tokens,
            output_tokens: self.entry.output_tokens,
        }
    }

    /// The enablement this host holds for the agent, for any digest.
    pub fn recorded(&self) -> Option<&EnabledLaunch> {
        self.enabled.as_ref()
    }

    /// The agent's descriptor, every behaviour field at the kind's value.
    pub fn descriptor(&self) -> &'static AgentDescriptor {
        self.descriptor
    }
}

type Interned = (StandardAcpEntry, &'static AgentDescriptor);

/// The most distinct catalog agent entries one process holds descriptors for.
pub const MAX_DESCRIPTORS: usize = 1024;

static INTERNED: Mutex<Vec<Interned>> = Mutex::new(Vec::new());

fn interned(entry: &StandardAcpEntry) -> Option<&'static AgentDescriptor> {
    let mut held = INTERNED.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, descriptor)) = held.iter().find(|(seen, _)| seen == entry) {
        return Some(descriptor);
    }
    if held.len() >= MAX_DESCRIPTORS {
        return None;
    }
    let descriptor: &'static AgentDescriptor = Box::leak(Box::new(descriptor_of(entry)));
    held.push((entry.clone(), descriptor));
    Some(descriptor)
}

fn kept(text: &str) -> &'static str {
    Box::leak(text.to_owned().into_boxed_str())
}

fn descriptor_of(entry: &StandardAcpEntry) -> AgentDescriptor {
    let name = kept(entry.name.name());
    let arguments: Vec<&'static str> = entry.arguments.iter().map(|each| kept(each)).collect();
    AgentDescriptor {
        name,
        display_name: kept(&entry.display_name),
        provider_name: name,
        needs_sign_in: true,
        account_kinds: &[AccountKind::Default],
        mock_command: None,
        credential: Credential::Native,
        native_hooks: false,
        asks_before_every_tool: true,
        asks_before_every_command: true,
        terminal_sign_in: kept(&entry.terminal_sign_in),
        catalog_provider: name,
        model_maker: kept(&entry.display_name),
        reports_usage_limits: false,
        offered_at_setup: entry.offered_at_setup,
        launch: LaunchFacts {
            inherited_environment: &[],
            ambient_credential: &[],
            bundled: None,
            installed_arguments: Box::leak(arguments.into_boxed_slice()),
            api_key: None,
            remembers_rules: false,
            lease_login_variables: &[],
            api_key_prefix: None,
            sandbox_egress: None,
            terminal_program: None,
            account_home: None,
            login_variables: &[],
            terminal_sign_out: None,
            shell_environment: &[],
        },
        mark: entry.mark.as_deref().map_or(name, kept),
        figure: None,
        sign_in_art: name,
        key_hint: None,
        terminal_apps: &[],
        composer_default_model: Some(kept(&entry.default_model)),
        former_default_models: &[],
        usual_model: None,
    }
}
