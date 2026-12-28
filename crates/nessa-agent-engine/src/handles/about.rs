//! What an agent is and can do.

use crate::agent_execution::{
    agents::Agent,
    providers::{OperationCapabilities, ProviderIdentity},
};
use nessa_agent_domain::effective_capabilities::value_objects::EffectiveCapabilities;

/// What an agent is and can do, as it stands now. From
/// [`Agent::about`](super::Agent::about).
#[derive(Clone, Debug)]
pub struct About {
    agent: ProviderIdentity,
    model_limits: EffectiveCapabilities,
    operations: OperationCapabilities,
    stops_turns: bool,
    offered: bool,
}

impl About {
    pub(super) fn of(engine: &Agent) -> Self {
        let provider = engine.current_provider();
        Self {
            agent: provider.identity(),
            model_limits: provider.capabilities().clone(),
            operations: engine.operation_capabilities(),
            stops_turns: engine.supports_turn_cancel(),
            offered: provider.offered(),
        }
    }

    /// The agent program, its model, and what its context belongs to.
    pub fn agent(&self) -> &ProviderIdentity {
        &self.agent
    }

    /// How much the model takes and answers, and what it can do.
    pub fn model_limits(&self) -> &EffectiveCapabilities {
        &self.model_limits
    }

    /// What the running program can be asked to do. Nothing is known of it before
    /// the start.
    pub fn operations(&self) -> &OperationCapabilities {
        &self.operations
    }

    /// Whether [`Turn::stop`](super::Turn::stop) works on a turn that runs. `false` before
    /// the start, and it works on every other message anyway.
    pub fn stops_turns(&self) -> bool {
        self.stops_turns
    }

    /// Whether what it was opened with can still be started.
    pub fn offered(&self) -> bool {
        self.offered
    }
}
