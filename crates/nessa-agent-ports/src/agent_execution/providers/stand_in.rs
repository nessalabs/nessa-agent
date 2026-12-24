//! A stand-in agent for tests of what runs one: no process, no waiting on time.
//!
//! ```text
//! test ──▶ StandInAgent::new(capabilities).then([Conduct::Dies]) ──▶ Agent
//!                 └─ received(), opened(), closed(): what reached it
//! ```
//!
//! Each turn takes the next [`Conduct`]; when none is left the turn is answered
//! with its own text. It keeps the same contract as every real agent program
//! ([`super::contract_tests`]).
#![deny(missing_docs)]

use super::{
    AgentProvider, CleanupFuture, CleanupReport, CloseOutcome, ExecutionEventStream,
    ExecutionReport, HarnessHostIdentity, NativeExecutionHandoff, ObservationFailure,
    ObservationFailureCause, OpenedProviderSession, ProviderExecutionFuture,
    ProviderExecutionReply, ProviderIdentity, ProviderInputFuture, ProviderObservationFuture,
    ProviderOpenError, ProviderOpenFuture, ProviderOpenRequest, ProviderOperationFailure,
    ProviderOperationFuture, ProviderSession, ProviderSessionBackend, ProviderSessionState,
    SessionCloseRequest,
};
use crate::agent_execution::{
    agents::AgentError,
    executions::{ExecutionEvent, ExecutionRequest, ExecutionUpdate},
    permissions::{
        PermissionAnswer, PermissionCancellation, PermissionCancellationRequest,
        PermissionResolution, PermissionSelectionState, QuestionAnswer,
    },
};
use nessa_agent_domain::agent_execution::{
    executions::{ExecutionId, ExecutionOutcome, MessageChunk},
    sessions::ExecutionSessionId,
};
use nessa_agent_domain::effective_capabilities::value_objects::EffectiveCapabilities;
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};
use tokio::sync::{oneshot, watch};

/// What an agent does with one turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Conduct {
    /// Says the turn's own text back and finishes.
    Answers,
    /// Says [`WORKING`] and then nothing, until it is cancelled or closed.
    Stalls,
    /// Is gone before it says anything.
    Dies,
    /// Answers with something that cannot be read.
    Malformed,
    /// Says [`WORKING`], and is gone before the turn's answer arrives.
    LosesAnswer,
}

/// What a turn that says something and does not finish has said.
pub const WORKING: &str = "working";

#[derive(Default)]
struct Seen {
    conducts: VecDeque<Conduct>,
    finishes: bool,
    received: Vec<ExecutionRequest>,
    opened: Vec<Option<ExecutionSessionId>>,
    closed: Vec<SessionCloseRequest>,
}

type Shared = Arc<Mutex<Seen>>;

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

/// An agent that answers in memory, and breaks when a test says so.
pub struct StandInAgent {
    capabilities: EffectiveCapabilities,
    seen: Shared,
}

impl StandInAgent {
    /// An agent with these limits, which answers every turn.
    pub fn new(capabilities: EffectiveCapabilities) -> Self {
        Self {
            capabilities,
            seen: Shared::default(),
        }
    }

    /// Do `conducts` with the turns after the ones already planned, in order.
    #[must_use]
    pub fn then(self, conducts: impl IntoIterator<Item = Conduct>) -> Self {
        lock(&self.seen).conducts.extend(conducts);
        self
    }

    /// Take a stop of a turn for its end: the turn completes, as if it had been done.
    #[must_use]
    pub fn finishing_when_stopped(self) -> Self {
        lock(&self.seen).finishes = true;
        self
    }

    /// Every turn that was handed over, in order.
    pub fn received(&self) -> Vec<ExecutionRequest> {
        lock(&self.seen).received.clone()
    }

    /// Every opening, with the context it asked to restore.
    pub fn opened(&self) -> Vec<Option<ExecutionSessionId>> {
        lock(&self.seen).opened.clone()
    }

    /// Every close that ended a connection.
    pub fn closed(&self) -> Vec<SessionCloseRequest> {
        lock(&self.seen).closed.clone()
    }
}

impl AgentProvider for StandInAgent {
    fn harness_host_identity(&self) -> HarnessHostIdentity<'_> {
        HarnessHostIdentity::local()
    }

    fn identity(&self) -> ProviderIdentity {
        ProviderIdentity::new("stand-in", "stand-in", "stand-in")
            .unwrap_or_else(|error| panic!("the stand-in's identity is valid: {error:?}"))
    }

    fn capabilities(&self) -> &EffectiveCapabilities {
        &self.capabilities
    }

    fn open(&self, request: ProviderOpenRequest) -> ProviderOpenFuture<'_> {
        let (_, restore, control) = request.into_parts();
        Box::pin(async move {
            if control.requested().is_some() {
                return Err(ProviderOpenError::no_resources(AgentError::Closed));
            }
            let id = {
                let mut seen = lock(&self.seen);
                seen.opened.push(restore.clone());
                restore.unwrap_or_else(|| {
                    ExecutionSessionId::new(format!("stand-in-{}", seen.opened.len()))
                        .unwrap_or_else(|error| panic!("the stand-in's id is valid: {error:?}"))
                })
            };
            let line = Arc::new(watch::Sender::new(Line {
                runs: VecDeque::from([Run::default()]),
                ..Line::default()
            }));
            Ok(OpenedProviderSession {
                session: ProviderSession::new(
                    id,
                    Arc::new(Connection {
                        seen: self.seen.clone(),
                        line: line.clone(),
                    }),
                    self.capabilities.clone(),
                ),
                events: Box::new(Reader(line)),
            })
        })
    }
}

type EndOfRun = Option<(AgentError, ObservationFailureCause)>;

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

/// Every fact of one connection. Each step on it is one change under its lock.
#[derive(Default)]
struct Line {
    runs: VecDeque<Run>,
    turn: Option<Turn>,
    unread: bool,
}

impl Line {
    fn run(&mut self) -> &mut Run {
        self.runs
            .back_mut()
            .unwrap_or_else(|| panic!("a connection always has a run"))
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

    fn say(&mut self, id: &ExecutionId, update: ExecutionUpdate) {
        self.run()
            .said
            .push_back(ExecutionEvent::new(id.clone(), update));
    }

    fn finish(&mut self, outcome: ExecutionOutcome) {
        let Some(turn) = self.turn.take() else { return };
        self.say(&turn.id, ExecutionUpdate::Finished(outcome));
        let _ = turn.reply.send(settled(
            Some(Ok(outcome)),
            None,
            ProviderSessionState::Usable,
        ));
    }

    /// The agent is gone: `answered` is what it said to a running turn.
    fn end(&mut self, answered: Option<ExecutionOutcome>, failure: EndOfRun) -> CleanupReport {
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

struct Connection {
    seen: Shared,
    line: Arc<watch::Sender<Line>>,
}

fn step<T>(line: &watch::Sender<Line>, change: impl FnOnce(&mut Line) -> T) -> T {
    let mut changed = None;
    line.send_modify(|line| changed = Some(change(line)));
    changed.unwrap_or_else(|| panic!("a change always runs"))
}

struct Reader(Arc<watch::Sender<Line>>);

impl ExecutionEventStream for Reader {
    fn next(&mut self) -> ProviderObservationFuture<'_> {
        Box::pin(async {
            let mut changes = self.0.subscribe();
            loop {
                changes.mark_unchanged();
                let mut read = None;
                self.0.send_if_modified(|line| {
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
        step(&self.0, |line| {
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

impl Drop for Connection {
    fn drop(&mut self) {
        self.stop(&SessionCloseRequest::SessionHandlesDropped);
    }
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

impl Connection {
    fn stop(&self, request: &SessionCloseRequest) -> CleanupReport {
        step(&self.line, |line| {
            if let Some(ended) = &line.run().ended {
                return ended.cleanup.clone();
            }
            lock(&self.seen).closed.push(request.clone());
            line.end(Some(ExecutionOutcome::Cancelled), failed_by(request))
        })
    }

    /// Take the turn and do with it what the test planned, in one step.
    ///
    /// The handoff runs inside the step, so a caller must not hold what its
    /// handoff takes while it awaits this connection.
    fn begin(
        &self,
        number: u64,
        input: &ExecutionRequest,
        handoff: &NativeExecutionHandoff,
        reply: oneshot::Sender<ProviderExecutionReply>,
    ) -> Result<(), AgentError> {
        step(&self.line, |line| {
            if !line.is_running(number) {
                return Err(AgentError::Closed);
            }
            handoff()?;
            if line.turn.is_some() {
                return Err(AgentError::Busy);
            }
            let id = input.execution_id.clone();
            line.turn = Some(Turn {
                id: id.clone(),
                reply,
            });
            let conduct = {
                let mut seen = lock(&self.seen);
                seen.received.push(input.clone());
                seen.conducts.pop_front().unwrap_or(Conduct::Answers)
            };
            let message = |text| ExecutionUpdate::Message(MessageChunk::text(text));
            let gone = AgentError::Transport("the agent ended".into());
            let unreadable = AgentError::Protocol("the answer cannot be read".into());
            let broken = |error| Some((error, ObservationFailureCause::ExecutionFailed));
            match conduct {
                Conduct::Answers => {
                    line.say(&id, message(input.user_message.text_str()));
                    line.finish(ExecutionOutcome::Completed);
                }
                Conduct::Stalls => line.say(&id, message(WORKING)),
                Conduct::Dies => {
                    line.end(None, broken(gone));
                }
                Conduct::Malformed => {
                    line.end(None, broken(unreadable));
                }
                Conduct::LosesAnswer => {
                    line.say(&id, message(WORKING));
                    line.end(None, broken(gone));
                }
            }
            Ok(())
        })
    }
}

impl ProviderSessionBackend for Connection {
    fn prepare_invocation(&self) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async { step(&self.line, Line::live).map(|_| ()) })
    }

    fn supports_turn_cancel(&self) -> bool {
        true
    }

    fn cancel_turn(&self, id: ExecutionId) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async move {
            step(&self.line, |line| {
                if line.run().ended.is_some() {
                    return Err(ProviderOperationFailure::new(
                        AgentError::Closed,
                        ProviderSessionState::CleanupRequired,
                    ));
                }
                if line.turn.as_ref().is_none_or(|turn| turn.id != id) {
                    return Err(ProviderOperationFailure::new(
                        AgentError::Unsupported("turn is not active".into()),
                        ProviderSessionState::Usable,
                    ));
                }
                line.finish(if lock(&self.seen).finishes {
                    ExecutionOutcome::Completed
                } else {
                    ExecutionOutcome::Cancelled
                });
                Ok(())
            })
        })
    }

    fn execute(
        &self,
        input: ProviderInputFuture,
        handoff: NativeExecutionHandoff,
    ) -> ProviderExecutionFuture<'_> {
        Box::pin(async move {
            let number = match step(&self.line, Line::live) {
                Ok(number) => number,
                Err(failure) => {
                    let (error, state) = failure.into_parts();
                    return settled(None, Some(error), state);
                }
            };
            let mut line = self.line.subscribe();
            let prepared = tokio::select! {
                biased;
                _ = line.wait_for(|line| !line.is_running(number)) => Err(AgentError::Closed),
                input = input => input,
            };
            let (reply, answer) = oneshot::channel();
            let begun = prepared.and_then(|input| self.begin(number, &input, &handoff, reply));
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
        })
    }

    fn close(&self, request: SessionCloseRequest) -> CleanupFuture<'_> {
        Box::pin(async move { self.stop(&request) })
    }

    fn answer_question(&self, _: QuestionAnswer) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async {
            Err(ProviderOperationFailure::before_effect(
                AgentError::Unsupported("the stand-in asks nothing".into()),
            ))
        })
    }

    fn answer_permission(
        &self,
        _: PermissionAnswer,
    ) -> ProviderOperationFuture<'_, PermissionResolution> {
        Box::pin(async {
            Err(ProviderOperationFailure::permission_answer(
                AgentError::StalePermission,
                ProviderSessionState::Usable,
                PermissionSelectionState::Pending,
            ))
        })
    }

    fn cancel_permission(
        &self,
        _: PermissionCancellationRequest,
    ) -> ProviderOperationFuture<'_, PermissionCancellation> {
        Box::pin(async {
            Err(ProviderOperationFailure::before_effect(
                AgentError::StalePermission,
            ))
        })
    }
}
