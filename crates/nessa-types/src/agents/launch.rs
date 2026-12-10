//! What one launch of an agent is: which agent, under which account, with
//! which model, from which program.
//!
//! ```text
//! LaunchIdentity { agent, account, model } + LaunchSource ──▶ one provider builder
//! OpeningGate(identity, purpose) ──▶ lease | refused, before each process starts
//! lease.spawned(group) ──▶ the held child runs ──▶ process ends ──▶ lease dropped
//! ```
//!
//! The provider builder is the only reader of these values. The account
//! registry is the gate: each process an opening starts is admitted on its
//! own, and the lease it gets is held for as long as that process runs.

use super::AgentId;

/// Which account a launch runs under.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum AccountRef {
    /// The sign-in the agent finds on its own on this machine.
    Default,
    /// A registered account, by the id its registry gives it.
    Registered(super::accounts::AgentAccountId),
}

/// One launch's identity: the agent, the account and the model it runs.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct LaunchIdentity {
    /// The agent.
    pub agent: AgentId,
    /// The account it runs under.
    pub account: AccountRef,
    /// The catalog model id, or none for the agent's own default.
    pub model: Option<String>,
}

impl LaunchIdentity {
    /// `agent` under its default account and default model.
    pub fn default_of(agent: AgentId) -> Self {
        Self {
            agent,
            account: AccountRef::Default,
            model: None,
        }
    }
}

/// Which program a launch starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LaunchSource {
    /// The adapter shipped inside Nessa.
    Bundled,
    /// The program the person installed on this machine.
    Installed,
    /// The agent's mock, the descriptor's `mock_command`: no account and no
    /// credential, for tests and demos.
    Mock,
}

/// Why a process of an agent is about to start.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OpeningPurpose {
    /// A conversation turn.
    Turn,
    /// Resuming a session after a restart.
    Resume,
    /// Reading a session's history from the agent.
    Read,
    /// A scheduled continuation that is due.
    Delivery,
    /// A call an MCP app makes through the chat.
    App,
    /// Warming a process up before the first turn.
    WarmUp,
    /// Asking the agent whether it is signed in, or its limits.
    StatusProbe,
    /// Deleting the agent's own record of a session.
    Delete,
    /// A removal's own logout, the one opening on an account being removed.
    Logout,
}

/// Why an opening was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpeningRefusal {
    /// The stable code the wire reports.
    pub code: &'static str,
}

/// One admitted process, held from just before it starts until it ends.
///
/// Dropping it says the process has ended: its lease and its record go.
pub trait OpeningLease: Send + Sync {
    /// The started child's process group, while the child is still held:
    /// it runs nothing until this returns. A refusal ends the child unrun.
    fn spawned(&mut self, group: u32) -> Result<(), OpeningRefusal>;
}

/// Decides, before each process starts, whether a launch may open it.
pub trait OpeningGate: Send + Sync {
    /// Admit or refuse one process of `identity` opening for `purpose`.
    fn admit(
        &self,
        identity: &LaunchIdentity,
        purpose: OpeningPurpose,
    ) -> Result<Box<dyn OpeningLease>, OpeningRefusal>;
}

/// A gate that admits every opening and records nothing: for launches that
/// touch no account, and for tests.
#[derive(Clone, Copy, Debug, Default)]
pub struct AdmitAll;

/// The lease [`AdmitAll`] hands out.
#[derive(Clone, Copy, Debug, Default)]
pub struct Unrecorded;

impl OpeningLease for Unrecorded {
    fn spawned(&mut self, _: u32) -> Result<(), OpeningRefusal> {
        Ok(())
    }
}

impl OpeningGate for AdmitAll {
    fn admit(
        &self,
        _: &LaunchIdentity,
        _: OpeningPurpose,
    ) -> Result<Box<dyn OpeningLease>, OpeningRefusal> {
        Ok(Box::new(Unrecorded))
    }
}

/// How Nessa starts an agent on this machine.
#[derive(Debug, PartialEq, Eq)]
pub struct LaunchFacts {
    /// The variables of the gateway's own environment a launch hands this
    /// agent beside the shared ones: the agent's own directory variables, and
    /// never a pointer into another agent's configuration.
    pub inherited_environment: &'static [&'static str],
    /// The variables of the gateway's own environment a launch hands this
    /// agent as its sign-in when Nessa keeps none for it.
    pub ambient_credential: &'static [&'static str],
    /// The adapter the desktop bundle ships for it, when there is one.
    pub bundled: Option<BundledAdapter>,
    /// The arguments an installed copy of it is started with.
    pub installed_arguments: &'static [&'static str],
    /// How it runs when it signs in with an API key Nessa keeps, when it does.
    pub api_key: Option<ApiKeyLaunch>,
    /// Whether it is offered the permission rules a person chose to remember,
    /// and answers a waiting review from one.
    pub remembers_rules: bool,
    /// The variables its harness reads a leased login from, the first being
    /// where a login goes unless it is an API key.
    pub lease_login_variables: &'static [&'static str],
    /// How its API keys begin, when they can be told apart from its other
    /// logins: such a login goes in its kept API key variable.
    pub api_key_prefix: Option<&'static str>,
    /// The model egress provider that serves it when a team chat runs it in
    /// a sandbox; none for an agent no team chat runs.
    pub sandbox_egress: Option<&'static str>,
    /// How its interactive program names a terminal's title, when a terminal
    /// can tell it is running there.
    pub terminal_program: Option<TerminalProgram>,
    /// The variable that names the folder it keeps its sign-in and settings
    /// in, which an account of its own other than `default` points at that
    /// account's folder; none for an agent with no such account.
    pub account_home: Option<&'static str>,
    /// Every variable it would take a sign-in from. A launch on an account
    /// other than `default` hands it none of them but the account's own key,
    /// so nothing outranks the account's login.
    pub login_variables: &'static [&'static str],
    /// The command that signs it out of the folder its home variable names,
    /// written as a person types it (its program first); none for an agent
    /// with no folder account. Removing a folder account runs the words
    /// after the program with the installed program, so a login the vendor
    /// keeps outside the folder (a keyring entry named for it) goes too.
    pub terminal_sign_out: Option<&'static str>,
    /// The login-shell variables a capture reads for it, each with its role.
    pub shell_environment: &'static [ShellVariable],
}

/// One login-shell variable a capture reads.
#[derive(Debug, PartialEq, Eq)]
pub struct ShellVariable {
    /// The variable's name.
    pub name: &'static str,
    /// What the capture keeps of it.
    pub role: ShellVariableRole,
}

/// What a capture keeps of a login-shell variable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ShellVariableRole {
    /// Its value: it chooses a provider, region, profile or endpoint.
    Selector,
    /// Its value: a proxy or certificate of this machine's network, which
    /// every launch here needs whoever it signs in as.
    Plumbing,
    /// Its value: a file the provider's sign-in reads, which belongs to the
    /// person whose shell it came from, as a selector does, but does not
    /// choose the provider.
    ProviderFile,
    /// Its name only, when present.
    Credential,
}

/// How an agent's interactive program is recognised from a terminal title.
#[derive(Debug, PartialEq, Eq)]
pub struct TerminalProgram {
    /// The app name a recognised terminal reports.
    pub app: &'static str,
    /// Whole titles, lowercased, that are the program.
    pub titles: &'static [&'static str],
    /// The name, lowercased, a title starts with before a space, `:`, ` -`
    /// or ` —`, or ends with after ` - ` or ` — `.
    pub name: &'static str,
}

/// A bundled ACP adapter that drives the agent's own program.
#[derive(Debug, PartialEq, Eq)]
pub struct BundledAdapter {
    /// The program that runs the adapter.
    pub command: &'static str,
    /// The adapter's entry, relative to the bundle's resource root.
    pub entry: &'static str,
    /// The variable that tells the adapter which agent program to drive: the
    /// managed installation, or the descriptor's mock.
    pub executable_variable: &'static str,
    /// The catalog model it runs until someone configures another.
    pub default_model: &'static str,
}

/// How an agent that signs in with a kept API key runs.
#[derive(Debug, PartialEq, Eq)]
pub struct ApiKeyLaunch {
    /// The catalog model it runs until someone configures another.
    pub default_model: &'static str,
    /// The variable of the gateway's own environment that holds the key
    /// standalone, and that the key is handed to the agent in.
    pub variable: &'static str,
    /// The context budget of a turn.
    pub context_tokens: u32,
    /// The output budget of a turn.
    pub output_tokens: u32,
    /// Whether each conversation picks its own model.
    pub model_per_conversation: bool,
    /// Whether its current profile is warmed up when the gateway starts.
    pub warm_up_at_start: bool,
    /// Whether, when Nessa keeps no key for it, it runs on the login its
    /// `terminal_sign_in` command makes.
    pub own_sign_in: bool,
}
