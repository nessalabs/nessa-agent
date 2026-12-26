//! What an agent runs with, and changing it.

use super::{
    agent::with_settings,
    errors::{settings_failure, ProviderNotUsed, SettingsError},
    Agent,
};
use crate::agent_execution::agents::Stopped;
use crate::agent_execution::providers::{
    AgentProvider, ApprovalMode, ModelChangeCause, ModelChangeTiming,
};
use nessa_agent_domain::model_metadata::value_objects::{EffortLevel, EffortLevels};
use std::sync::Arc;

/// From when a changed setting holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holds {
    /// From now on, also for the rest of a turn that runs.
    FromNow,
    /// From the next turn on. One that runs goes on as it began.
    NextTurn,
}

/// What an agent runs with. From [`Agent::settings`](super::Agent::settings).
///
/// A change is recorded with who acts, and saved: a new agent on the session has it.
/// It needs a started agent on which no message waits, and goes on when its caller
/// stops waiting. While it goes on, no message starts.
#[derive(Clone, Debug)]
pub struct Settings {
    handle: Agent,
}

impl Settings {
    pub(super) fn new(handle: Agent) -> Self {
        Self { handle }
    }

    /// The id of its model.
    pub fn model(&self) -> String {
        let identity = self.handle.engine().provider_identity();
        identity.model_id().to_owned()
    }

    /// Run the model with this exact id. The agent keeps what it may do before it asks,
    /// and its effort when the model offers that.
    ///
    /// # Errors
    /// [`SettingsError::applied`] says whether it may have changed. After `No`, the old
    /// model still holds.
    pub async fn set_model(&self, id: impl Into<String>) -> Result<Holds, SettingsError> {
        let id = id.into();
        let engine = self.handle.engine();
        if self.model() == id {
            return if engine.stopped() == Some(Stopped::ByCaller) {
                Err(SettingsError::Closed)
            } else if engine.runs_another_model() {
                Ok(Holds::NextTurn)
            } else {
                Ok(Holds::FromNow)
            };
        }
        let models = self.handle.models().ok_or_else(|| {
            SettingsError::Unsupported("this agent was opened without other models".into())
        })?;
        let provider = models(&id).map_err(|why| SettingsError::Refused(why.to_string()))?;
        let provider = with_settings(
            provider.as_ref(),
            engine.approval_mode(),
            engine.effort_level(),
        )
        .map_err(|error| SettingsError::Refused(error.to_string()))?;
        let used = self.use_provider(provider).await;
        used.map_err(|refused| refused.why)
    }

    /// [`Self::set_model`] for a host that makes its own provider. It has to run the
    /// same agent program on the same context.
    ///
    /// # Errors
    /// As [`Self::set_model`], with the step that refused it.
    pub async fn use_provider(
        &self,
        provider: Arc<dyn AgentProvider>,
    ) -> Result<Holds, ProviderNotUsed> {
        let engine = self.handle.engine();
        match engine.set_model(provider, self.handle.acts()).await {
            Ok(effect) => Ok(match effect.timing() {
                ModelChangeTiming::SubsequentResponses => Holds::FromNow,
                ModelChangeTiming::NextTurn => Holds::NextTurn,
            }),
            Err(failure) => Err(ProviderNotUsed {
                cause: failure
                    .model_change_cause()
                    .unwrap_or(ModelChangeCause::Interrupted),
                why: settings_failure(&failure, engine.stopped()),
            }),
        }
    }

    /// What it may do before it asks. `None` when its program doesn't say.
    pub fn approval_mode(&self) -> Option<ApprovalMode> {
        self.handle.engine().approval_mode()
    }

    /// Change what it may do before it asks. A review that waits still waits.
    ///
    /// # Errors
    /// As [`Self::set_model`].
    pub async fn set_approval_mode(&self, mode: ApprovalMode) -> Result<Holds, SettingsError> {
        let engine = self.handle.engine();
        match engine.set_approval_mode(mode, self.handle.acts()).await {
            Ok(()) => Ok(Holds::FromNow),
            Err(failure) => Err(settings_failure(&failure, engine.stopped())),
        }
    }

    /// Whether the agent program is given the host's instructions. One that runs
    /// under its own reads only what a message says.
    pub fn instructed(&self) -> bool {
        self.handle.engine().instructed()
    }

    /// How hard the model thinks. `None` when that is up to the agent program.
    pub fn effort(&self) -> Option<EffortLevel> {
        self.handle.engine().effort_level()
    }

    /// What [`Self::set_effort`] takes. `None` before the start, and for a model that
    /// has no effort.
    pub fn efforts(&self) -> Option<EffortLevels> {
        self.handle.engine().effort_levels()
    }

    /// Change how hard the model thinks. The agent has to be idle.
    ///
    /// # Errors
    /// As [`Self::set_model`].
    pub async fn set_effort(&self, level: EffortLevel) -> Result<Holds, SettingsError> {
        let engine = self.handle.engine();
        match engine.set_effort_level(level, self.handle.acts()).await {
            Ok(()) => Ok(Holds::NextTurn),
            Err(failure) => Err(settings_failure(&failure, engine.stopped())),
        }
    }
}
