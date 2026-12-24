//! What an agent does now.

use crate::agent_execution::agents::{Agent, Phase, Stage};
use nessa_agent_domain::agent_execution::executions::ExecutionId;
use std::fmt;
use tokio::sync::watch;

/// One reading of an agent. From
/// [`Agent::state`](super::Agent::state).
///
/// All of it held at one moment, and any of it can have changed since.
#[derive(Clone)]
pub struct State {
    phase: Phase,
    unfinished: Vec<Unfinished>,
    may_hold_program: bool,
    program_group: Option<watch::Receiver<u32>>,
}

/// A message that was taken and has not ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unfinished {
    id: ExecutionId,
    stage: Stage,
}

impl Unfinished {
    /// The message's id.
    pub fn id(&self) -> &str {
        self.id.as_str()
    }

    /// How far it is.
    pub fn stage(&self) -> Stage {
        self.stage
    }
}

impl fmt::Debug for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("State")
            .field("phase", &self.phase)
            .field("unfinished", &self.unfinished)
            .field("may_hold_program", &self.may_hold_program)
            .finish_non_exhaustive()
    }
}

impl State {
    pub(super) fn of(engine: &Agent) -> Self {
        let reading = engine.reading();
        let unfinished = reading.unfinished.into_iter();
        Self {
            phase: reading.phase,
            unfinished: unfinished
                .map(|(id, stage)| Unfinished { id, stage })
                .collect(),
            may_hold_program: reading.may_hold_program,
            program_group: reading.program_group,
        }
    }

    /// What it can do.
    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// Every message that was taken and has not ended, in the order they were taken.
    /// The agent is idle when there is none. A message is not in it any more once its
    /// [`Turn::result`](super::Turn::result) is there.
    ///
    /// [`Queue::list`](super::Queue::list) has the order in which the waiting ones run.
    pub fn unfinished(&self) -> &[Unfinished] {
        &self.unfinished
    }

    /// Whether its program may still run, or a file it uses may not be free yet.
    /// `false` can become `true` as soon as something starts it.
    pub fn may_hold_program(&self) -> bool {
        self.may_hold_program
    }

    /// The process group its program runs in, and each new one, for a host that shows
    /// what the program serves. `None` when it doesn't run or its adapter doesn't say.
    pub fn program_group(&self) -> Option<watch::Receiver<u32>> {
        self.program_group.clone()
    }
}
