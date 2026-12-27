#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToolSource {
    Agent(nessa_types::agents::AgentId),
    Gateway,
}

impl ToolSource {
    pub fn of(agent: nessa_types::agents::AgentId) -> Option<Self> {
        nessa_types::agents::vendors::compiled(agent)?
            .asks_before_every_tool
            .then_some(Self::Agent(agent))
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::of(nessa_types::agents::AgentId::parse(name)?)
    }

    pub fn any_agent() -> Option<Self> {
        nessa_types::agents::vendors::ids().find_map(Self::of)
    }

    pub fn name(&self) -> &str {
        match self {
            Self::Agent(agent) => agent.name(),
            Self::Gateway => "gateway",
        }
    }

    pub fn keeps_folder_grants(self) -> bool {
        match self {
            Self::Agent(agent) => nessa_types::agents::vendors::compiled(agent)
                .is_some_and(|descriptor| descriptor.asks_before_every_command),
            Self::Gateway => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolCall<'a> {
    source: ToolSource,
    name: &'a str,
}

impl<'a> ToolCall<'a> {
    pub fn new(source: ToolSource, name: &'a str) -> Self {
        Self { source, name }
    }

    pub fn source(&self) -> ToolSource {
        self.source
    }

    pub fn name(&self) -> &'a str {
        self.name
    }
}
