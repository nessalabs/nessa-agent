//! The state of one agent session whose turns run in this process: its runs,
//! the turn that is under way, and what its reader has not seen yet.
//!
//! ```text
//! backend ──▶ SessionLine::{live, execute, cancel, stop}
//! turn    ──▶ SessionLine::change(Line::{say, finish, end})
//! reader  ◀── SessionLine::reader()
//! ```
//!
//! Arrows are calls, and for the reader what it is given. It keeps the
//! contract every agent program has (`contract_tests`).
#![deny(missing_docs)]

use super::{
    CleanupReport, CloseOutcome, ExecutionEventStream, ExecutionReport, NativeExecutionHandoff,
    ObservationFailure, ObservationFailureCause, ProviderExecutionReply, ProviderInputFuture,
    ProviderObservationFuture, ProviderOperationFailure, ProviderSessionState, SessionCloseRequest,
};
use crate::agent_execution::{
    agents::AgentError,
    executions::{ExecutionEvent, ExecutionRequest, ExecutionUpdate},
};
use nessa_agent_domain::agent_execution::executions::{ExecutionId, ExecutionOutcome};
use std::{collections::VecDeque, sync::Arc};
use tokio::sync::{oneshot, watch};

/// Why a run ended, when it did not simply stop.
pub type EndOfRun = Option<(AgentError, ObservationFailureCause)>;

/// One start of the agent, from an open or from the first turn after an end.
#[derive(Default)]
struct Run {
    number: u64,
    said: VecDeque<ExecutionEvent>,
    ended: Option<Ended>,
}

struct Ended {
    failure: EndOfRun,
    cleanup: CleanupReport,
    /// The reader, or the caller of a turn, already has the failure.
    told: bool,
    /// Its events have ended: the reader said so, or a new run replaced it.
    over: bool,
}

struct Turn {
    id: ExecutionId,
    reply: oneshot::Sender<ProviderExecutionReply>,
}

/// Every fact of one session. Each step on it is one change under its lock.
#[derive(Default)]
pub struct Line {
    runs: VecDeque<Run>,
    turn: Option<Turn>,
    unread: bool,
}

impl Line {
    fn run(&mut self) -> &mut Run {
        self.runs
            .back_mut()
            .unwrap_or_else(|| panic!("a session always has a run"))
    }

    /// Start again after an end, once its failure was told.
    fn live(&mut self) -> Result<u64, ProviderOperationFailure> {
        let unread = self.unread;
        let run = self.run();
        let number = run.number;
        let Some(ended) = &mut run.ended else {
            return Ok(number);
        };
        let state = ProviderSessionState::CleanupReported(ended.cleanup.clone());
        if let Some((error, _)) = &ended.failure {
            if !std::mem::replace(&mut ended.told, true) {
                return Err(ProviderOperationFailure::new(error.clone(), state));
            }
        }
        if unread {
            return Err(ProviderOperationFailure::new(
                AgentError::Backpressure,
                state,
            ));
        }
        ended.over = true;
        self.runs.push_back(Run {
            number: number + 1,
            ..Run::default()
        });
        Ok(number + 1)
    }

    fn is_running(&self, number: u64) -> bool {
        self.runs
            .back()
            .is_some_and(|run| run.number == number && run.ended.is_none())
    }

    /// The turn under way.
    pub fn turn(&self) -> Option<&ExecutionId> {
        self.turn.as_ref().map(|turn| &turn.id)
    }

    /// Tell the reader `update` of the turn `id`.
    pub fn say(&mut self, id: &ExecutionId, update: ExecutionUpdate) {
        self.run()
            .said
            .push_back(ExecutionEvent::new(id.clone(), update));
    }

    /// End the turn under way with `outcome`; the agent goes on.
    pub fn finish(&mut self, outcome: ExecutionOutcome) {
        let Some(turn) = self.turn.take() else { return };
        self.say(&turn.id, ExecutionUpdate::Finished(outcome));
        let _ = turn.reply.send(settled(
            Some(Ok(outcome)),
            None,
            ProviderSessionState::Usable,
        ));
    }

    /// The agent is gone: `answered` is what it said to a running turn.
    pub fn end(&mut self, answered: Option<ExecutionOutcome>, failure: EndOfRun) -> CleanupReport {
        let error = failure.as_ref().map(|(error, _)| error.clone());
        let cleanup = CleanupReport::confirmed(CloseOutcome { forced: false })
            .with_operation_failure(error.clone());
        let turn = self.turn.take();
        let mut published = failure;
        if let Some(turn) = &turn {
            match (&mut published, answered) {
                (None, Some(outcome)) => self.say(&turn.id, ExecutionUpdate::Finished(outcome)),
                (Some((error, _)), Some(outcome)) => {
                    *error = AgentError::ExecutionObservation {
                        error: Box::new(error.clone()),
                        execution_result: Some(Box::new(Ok(outcome))),
                    };
                }
                (_, None) => {}
            }
        }
        let told = turn.is_some_and(|turn| {
            let state = ProviderSessionState::CleanupReported(cleanup.clone());
            turn.reply
                .send(settled(answered.map(Ok), error, state))
                .is_ok()
        });
        self.run().ended = Some(Ended {
            failure: published,
            cleanup: cleanup.clone(),
            told,
            over: false,
        });
        cleanup
    }

    /// The next thing the reader sees, or nothing yet.
    fn read(&mut self) -> Option<Result<Option<ExecutionEvent>, ObservationFailure>> {
        loop {
            let last = self.runs.len() == 1;
            let run = self.runs.front_mut()?;
            if let Some(event) = run.said.pop_front() {
                return Some(Ok(Some(event)));
            }
            let ended = run.ended.as_mut()?;
            if !std::mem::replace(&mut ended.over, true) {
                if let Some((error, cause)) = &ended.failure {
                    ended.told = true;
                    return Some(Err(ObservationFailure::new(error.clone(), *cause)));
                }
            }
            if last {
                return Some(Ok(None));
            }
            self.runs.pop_front();
        }
    }
}

fn settled(
    answered: Option<Result<ExecutionOutcome, AgentError>>,
    failure: Option<AgentError>,
    state: ProviderSessionState,
) -> ProviderExecutionReply {
    ProviderExecutionReply::Finished(ExecutionReport::new(answered, failure, state))
}

fn failed_by(request: &SessionCloseRequest) -> EndOfRun {
    match request {
        SessionCloseRequest::DeadlineExceeded => Some((
            AgentError::Deadline,
            ObservationFailureCause::DeadlineExceeded,
        )),
        SessionCloseRequest::ExecutionFailed | SessionCloseRequest::SessionFailed => {
            Some((AgentError::Closed, ObservationFailureCause::ExecutionFailed))
        }
        SessionCloseRequest::Explicit(_)
        | SessionCloseRequest::EventConsumerDropped
        | SessionCloseRequest::SessionHandlesDropped
        | SessionCloseRequest::PolicyRefusal => None,
    }
}

/// One session's [`Line`], shared by its backend, its turns and its reader.
#[derive(Clone)]
pub struct SessionLine(Arc<watch::Sender<Line>>);

impl Default for SessionLine {
    fn default() -> Self {
        Self(Arc::new(watch::Sender::new(Line {
            runs: VecDeque::from([Run::default()]),
            ..Line::default()
        })))
    }
}

impl SessionLine {
    /// Make one change under the lock.
    pub fn change<T>(&self, change: impl FnOnce(&mut Line) -> T) -> T {
        let mut changed = None;
        self.0.send_modify(|line| changed = Some(change(line)));
        changed.unwrap_or_else(|| panic!("a change always runs"))
    }

    /// Get the session ready for a turn, starting it again after an end.
    ///
    /// # Errors
    /// The failure of the last run, once, when nobody was told of it.
    pub fn live(&self) -> Result<(), ProviderOperationFailure> {
        self.change(Line::live).map(|_| ())
    }

    /// Take one turn and wait for its end. `begin` starts it, under the lock
    /// that also ran the handoff, so a caller must not hold what its handoff
    /// takes while it awaits this session.
    pub async fn execute(
        &self,
        input: ProviderInputFuture,
        handoff: NativeExecutionHandoff,
        begin: impl FnOnce(&mut Line, &ExecutionRequest),
    ) -> ProviderExecutionReply {
        let number = match self.change(Line::live) {
            Ok(number) => number,
            Err(failure) => {
                let (error, state) = failure.into_parts();
                return settled(None, Some(error), state);
            }
        };
        let mut changes = self.0.subscribe();
        let prepared = tokio::select! {
            biased;
            _ = changes.wait_for(|line| !line.is_running(number)) => Err(AgentError::Closed),
            input = input => input,
        };
        let (reply, answer) = oneshot::channel();
        let begun = prepared.and_then(|input| {
            self.change(|line| {
                if !line.is_running(number) {
                    return Err(AgentError::Closed);
                }
                handoff()?;
                if line.turn.is_some() {
                    return Err(AgentError::Busy);
                }
                line.turn = Some(Turn {
                    id: input.execution_id.clone(),
                    reply,
                });
                begin(line, &input);
                Ok(())
            })
        });
        if let Err(error) = begun {
            return ProviderExecutionReply::Rejected(error);
        }
        answer.await.unwrap_or_else(|_| {
            settled(
                None,
                Some(AgentError::Closed),
                ProviderSessionState::CleanupRequired,
            )
        })
    }

    /// Settle the running turn `id` as `outcome`, since a person stopped it.
    ///
    /// # Errors
    /// When that turn is not under way.
    pub fn cancel(
        &self,
        id: &ExecutionId,
        outcome: ExecutionOutcome,
    ) -> Result<(), ProviderOperationFailure> {
        self.change(|line| {
            if line.run().ended.is_some() {
                return Err(ProviderOperationFailure::new(
                    AgentError::Closed,
                    ProviderSessionState::CleanupRequired,
                ));
            }
            if line.turn() != Some(id) {
                return Err(ProviderOperationFailure::new(
                    AgentError::Unsupported("turn is not active".into()),
                    ProviderSessionState::Usable,
                ));
            }
            line.finish(outcome);
            Ok(())
        })
    }

    /// End the run for `request`, and say whether this call did it.
    pub fn stop(&self, request: &SessionCloseRequest) -> (CleanupReport, bool) {
        self.change(|line| {
            if let Some(ended) = &line.run().ended {
                return (ended.cleanup.clone(), false);
            }
            let cleanup = line.end(Some(ExecutionOutcome::Cancelled), failed_by(request));
            (cleanup, true)
        })
    }

    /// The session's events, in order.
    pub fn reader(&self) -> Box<dyn ExecutionEventStream> {
        Box::new(Reader(self.clone()))
    }
}

struct Reader(SessionLine);

impl ExecutionEventStream for Reader {
    fn next(&mut self) -> ProviderObservationFuture<'_> {
        Box::pin(async {
            let line = &self.0 .0;
            let mut changes = line.subscribe();
            loop {
                changes.mark_unchanged();
                let mut read = None;
                line.send_if_modified(|line| {
                    read = line.read();
                    false
                });
                if let Some(read) = read {
                    return read;
                }
                let _ = changes.changed().await;
            }
        })
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.0.change(|line| {
            line.unread = true;
            if line.run().ended.is_none() {
                line.end(
                    None,
                    Some((
                        AgentError::Backpressure,
                        ObservationFailureCause::ExecutionFailed,
                    )),
                );
            }
        });
    }
}
