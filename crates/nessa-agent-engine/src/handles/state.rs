//! What an agent does now.

use super::{EvidenceFault, StartFault};
use crate::agent_execution::agents::{Agent, AttachmentFailure, Phase, Stage};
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
    running: Option<ExecutionId>,
    may_hold_program: bool,
    program_group: Option<watch::Receiver<u32>>,
    start_fault: Option<StartFault>,
    unrecorded: Option<EvidenceFault>,
}

/// A message that was taken and has not ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unfinished {
    id: ExecutionId,
    run: ExecutionId,
    stage: Stage,
}

impl Unfinished {
    /// The message's id.
    pub fn id(&self) -> &str {
        self.id.as_str()
    }

    /// The run of it that this agent holds, which is what the session's records and
    /// events name. It is [`Self::id`] until the message goes on after a restart.
    pub fn run(&self) -> &ExecutionId {
        &self.run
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
            .field("running", &self.running)
            .field("may_hold_program", &self.may_hold_program)
            .field("start_fault", &self.start_fault)
            .field("unrecorded", &self.unrecorded)
            .finish_non_exhaustive()
    }
}

impl State {
    pub(super) fn of(engine: &Agent) -> Self {
        let reading = engine.reading();
        let unfinished = reading.unfinished.into_iter();
        let fault = |failure: &AttachmentFailure| StartFault::from(failure.error());
        let unrecorded = reading.attachment.evidence_failure();
        Self {
            phase: reading.phase,
            unfinished: unfinished
                .map(|(named, stage)| Unfinished {
                    id: named.message,
                    run: named.run,
                    stage,
                })
                .collect(),
            running: reading.running,
            may_hold_program: reading.may_hold_program,
            program_group: reading.program_group,
            start_fault: reading.attachment.failure().map(fault),
            unrecorded: unrecorded.map(|failure| match fault(failure) {
                StartFault::Store(_) | StartFault::Unrecorded(EvidenceFault::Store) => {
                    EvidenceFault::Store
                }
                _ => EvidenceFault::Audit,
            }),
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

    /// The run whose turn it is, [`Unfinished::run`] of the message. `None` between turns.
    pub fn running(&self) -> Option<&ExecutionId> {
        self.running.as_ref()
    }

    /// Whether its program may still run, or a file it uses may not be free yet.
    /// `false` can become `true` as soon as something starts it.
    pub fn may_hold_program(&self) -> bool {
        self.may_hold_program
    }

    /// Why its program is not there, when it did not start or could not start again.
    /// `None` in every other case, also when a close is needed for another reason.
    pub fn start_fault(&self) -> Option<&StartFault> {
        self.start_fault.as_ref()
    }

    /// The record of a start that is missing, also while the program runs.
    pub fn unrecorded(&self) -> Option<EvidenceFault> {
        self.unrecorded
    }

    /// The process group its program runs in, and each new one, for a host that shows
    /// what the program serves. `None` when it doesn't run or its adapter doesn't say.
    pub fn program_group(&self) -> Option<watch::Receiver<u32>> {
        self.program_group.clone()
    }
}
