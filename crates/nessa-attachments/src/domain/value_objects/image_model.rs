use nessa_types::agents::AgentId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageModel {
    agent: AgentId,
    model: Box<str>,
}

impl ImageModel {
    pub fn new(agent: AgentId, model: &str) -> Self {
        Self {
            agent,
            model: model.into(),
        }
    }

    pub fn agent(&self) -> AgentId {
        self.agent
    }

    pub fn model(&self) -> &str {
        &self.model
    }
}
