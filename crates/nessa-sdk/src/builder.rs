//! Puts an [`Agent`] together from ready-made parts.

use crate::adapters::{self, AgentProgram, Wanted};
use nessa_agent_domain::agent_execution::{
    prompts::{PromptSource, PromptSourceKind, SystemPrompt, SystemPromptBuilder},
    sessions::SessionId,
};
use nessa_agent_engine::agent_execution::sessions::SessionManager;
use nessa_agent_engine::handles::{
    Actor, Aftermath, Agent, AgentParts, Models, StartError, StartFault,
};
use nessa_agent_ports::agent_execution::{
    agents::AgentFuture,
    executions::{ExecutionAudit, ExecutionAuditRecord},
    providers::{AgentProvider, ApprovalMode},
    sessions::SessionStorage,
};
use std::{fmt, path::PathBuf, sync::Arc};

/// Builds an [`Agent`]. Every part it does not name has a default:
///
/// | Part | Default |
/// | --- | --- |
/// | [`audit`](Self::audit) | **none: every record is dropped** |
/// | [`model`](Self::model) | the one Nessa runs this agent with |
/// | [`approval_mode`](Self::approval_mode) | the agent asks before it changes anything |
/// | [`instructions`](Self::instructions) | the agent's own |
/// | [`sessions`](Self::sessions) | in memory, gone with this process |
/// | [`session`](Self::session) | a new one |
/// | [`acting_as`](Self::acting_as) | `owner`, through `nessa-sdk` |
///
/// ```no_run
/// use nessa_sdk::{AgentBuilder, Claude, Close, TurnEvent};
///
/// # async fn example() -> Result<(), Box<dyn std::error::Error>> {
/// let agent = AgentBuilder::new(Claude::at("claude-agent-acp"), ".")
///     .model("claude-opus-5")
///     .start()
///     .await?;
/// let mut turn = agent.send("Say hello").await?;
/// while let Some(event) = turn.next().await {
///     if let TurnEvent::Text(text) = event {
///         print!("{text}");
///     }
/// }
/// turn.result().await?;
/// agent.close(Close::WhenIdle).await?;
/// # Ok(())
/// # }
/// ```
#[must_use = "nothing is built before `open` or `start`"]
pub struct AgentBuilder {
    agent: Box<dyn AgentProgram>,
    workspace: PathBuf,
    model: Option<String>,
    approval_mode: ApprovalMode,
    instructions: Option<String>,
    sessions: Option<Arc<dyn SessionStorage>>,
    session: Option<String>,
    audit: Arc<dyn ExecutionAudit>,
    actor: Actor,
}

impl AgentBuilder {
    /// An agent that works in the folder `workspace`.
    pub fn new(agent: impl AgentProgram, workspace: impl Into<PathBuf>) -> Self {
        Self {
            agent: Box::new(agent),
            workspace: workspace.into(),
            model: None,
            approval_mode: ApprovalMode::Ask,
            instructions: None,
            sessions: None,
            session: None,
            audit: Arc::new(NoAudit),
            actor: Actor::new("owner", "nessa-sdk").expect("valid names"),
        }
    }

    /// Run the model with this exact id. It is not checked here, and an agent may
    /// start with one it doesn't have: then the first turn fails.
    ///
    /// This is for a new session. One that was opened before keeps its model:
    /// [`Settings::set_model`](crate::Settings::set_model) changes it.
    pub fn model(mut self, id: impl Into<String>) -> Self {
        self.model = Some(id.into());
        self
    }

    /// What the agent may do before it asks. Not every model offers every
    /// choice on every system; one that is not offered fails the opening. Once any
    /// setting of a session was changed, the session keeps the mode it had then, and
    /// only [`Settings::set_approval_mode`](crate::Settings::set_approval_mode) changes it.
    pub fn approval_mode(mut self, mode: ApprovalMode) -> Self {
        self.approval_mode = mode;
        self
    }

    /// Replace the agent's own instructions.
    pub fn instructions(mut self, text: impl Into<String>) -> Self {
        self.instructions = Some(text.into());
        self
    }

    /// Keep sessions here. A store that has to be shut down is shut down by
    /// whoever made it, after the agent was closed.
    pub fn sessions(mut self, storage: Arc<dyn SessionStorage>) -> Self {
        self.sessions = Some(storage);
        self
    }

    /// Open the session with this id, or begin one.
    pub fn session(mut self, id: impl Into<String>) -> Self {
        self.session = Some(id.into());
        self
    }

    /// Tell `audit` of every message, answer and close, with who asked for it. The
    /// agent stops when it does not take a record.
    pub fn audit(mut self, audit: impl ExecutionAudit + 'static) -> Self {
        self.audit = Arc::new(audit);
        self
    }

    /// Who acts through the agent's handles, as the records name them.
    /// [`Agent::acting_as`] gives a handle for somebody else.
    pub fn acting_as(mut self, actor: Actor) -> Self {
        self.actor = actor;
        self
    }

    /// Check everything and open the session, without starting the agent
    /// program. Messages can be sent already; they wait for [`Agent::start`].
    ///
    /// # Errors
    /// [`StartError::Failed`]: a setting is wrong, or the session could not be
    /// opened.
    pub async fn open(self) -> Result<Agent, StartError> {
        let failed = |why| StartError::Failed {
            why,
            also: Aftermath::default(),
        };
        let wanted = self.wanted().map_err(failed)?;
        let (provider, models) = program(self.agent, wanted).map_err(failed)?;
        let session = self.session.map(SessionId::new).transpose();
        let session = session.map_err(|error| failed(setting(error)))?;
        let storage = self.sessions.unwrap_or_else(adapters::sessions_in_memory);
        Agent::open(AgentParts {
            provider,
            session: SessionManager::open(session, storage, adapters::commit_clock()).await?,
            audit: self.audit,
            actor: self.actor,
            models: Some(models),
            hooks: Vec::new(),
            lifetime: None,
        })
        .await
    }

    /// [`Self::open`], then [`Agent::start`].
    ///
    /// # Errors
    /// Those of both.
    pub async fn start(self) -> Result<Agent, StartError> {
        let agent = self.open().await?;
        agent.start().await?;
        Ok(agent)
    }

    fn wanted(&self) -> Result<Wanted, StartFault> {
        Ok(Wanted {
            workspace: self.workspace.clone(),
            model: self.model.clone(),
            approval_mode: self.approval_mode,
            instructions: self.instructions.clone().map(prompt).transpose()?,
            audit: self.audit.clone(),
        })
    }
}

fn program(
    agent: Box<dyn AgentProgram>,
    wanted: Wanted,
) -> Result<(Arc<dyn AgentProvider>, Models), StartFault> {
    let provider = agent.provider(wanted.clone())?;
    let models = move |id: &str| {
        agent.provider(Wanted {
            model: Some(id.to_owned()),
            approval_mode: ApprovalMode::Ask,
            ..wanted.clone()
        })
    };
    Ok((provider, Arc::new(models)))
}

fn prompt(text: String) -> Result<SystemPrompt, StartFault> {
    PromptSource::new(PromptSourceKind::Core, "instructions")
        .and_then(|source| SystemPromptBuilder::new().text(source, text).build())
        .map_err(setting)
}

/// Takes every record and keeps none.
struct NoAudit;

impl ExecutionAudit for NoAudit {
    fn record(&self, _: ExecutionAuditRecord) -> AgentFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
}

fn setting(error: impl fmt::Display) -> StartFault {
    StartFault::Settings(error.to_string())
}

#[cfg(all(test, unix))]
#[path = "../tests/parts/builder.rs"]
mod tests;
