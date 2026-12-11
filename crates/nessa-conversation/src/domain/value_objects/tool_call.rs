//! A tool call a policy is asked about: the tool's name, and who named it.
//!
//! A name means something only next to the agent that gave it. Claude calls
//! its file reader `Read`; Codex names the kind of action, `read`; the gateway
//! runs its own tools, `run` among them. Neither is checked against a list
//! here: what a name allows is the tool policy's to say, so a name nothing
//! lists is a fact the policy sees, not an error.
//!
//! ```text
//! ToolCall ──source──▶ ToolSource (an agent that asks | Gateway)
//!     └─────name────▶ the tool's name, exactly as that source gave it
//! ```

/// Who named a tool: the agent harness that asked to call it, or the gateway
/// that runs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToolSource {
    /// An agent harness that asks before every tool call, naming its tools
    /// its own way (`Read`, `read`, `mcp__…`).
    Agent(nessa_types::agents::AgentId),
    /// The gateway's own environment tools (`run`, `artifacts_publish`).
    Gateway,
}

impl ToolSource {
    /// The source of `agent`'s calls, or `None` for an agent whose calls are
    /// not all asked about: a policy could judge only some of them.
    pub fn of(agent: nessa_types::agents::AgentId) -> Option<Self> {
        nessa_types::agents::vendors::compiled(agent)?
            .asks_before_every_tool
            .then_some(Self::Agent(agent))
    }

    /// The source `name` names, when it is an agent whose every tool call a
    /// policy sees.
    pub fn named(name: &str) -> Option<Self> {
        Self::of(nessa_types::agents::AgentId::parse(name)?)
    }

    /// The first agent source in listing order, for a question about rules
    /// that does not depend on which agent asked.
    pub fn any_agent() -> Option<Self> {
        nessa_types::agents::AgentRegistry::compiled()
            .ids()
            .find_map(Self::of)
    }

    /// The name `tools.cedar` compares.
    pub fn name(&self) -> &str {
        match self {
            Self::Agent(agent) => agent.name(),
            Self::Gateway => "gateway",
        }
    }

    /// Whether a turn on this source can keep a folder grant: its harness
    /// asks before every command too.
    pub fn keeps_folder_grants(self) -> bool {
        match self {
            Self::Agent(agent) => nessa_types::agents::vendors::compiled(agent)
                .is_some_and(|descriptor| descriptor.asks_before_every_command),
            Self::Gateway => false,
        }
    }
}

/// One tool call, as its source named it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolCall<'a> {
    source: ToolSource,
    name: &'a str,
}

impl<'a> ToolCall<'a> {
    /// The call `source` named `name`.
    pub fn new(source: ToolSource, name: &'a str) -> Self {
        Self { source, name }
    }

    /// Who named the tool.
    pub fn source(&self) -> ToolSource {
        self.source
    }

    /// The tool's name, exactly as its source gave it.
    pub fn name(&self) -> &'a str {
        self.name
    }
}
