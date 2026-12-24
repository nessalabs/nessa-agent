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
    AgentProvider, CleanupFuture, CleanupReport, HarnessHostIdentity, Line, NativeExecutionHandoff,
    ObservationFailureCause, OpenedProviderSession, ProviderExecutionFuture, ProviderIdentity,
    ProviderInputFuture, ProviderOpenError, ProviderOpenFuture, ProviderOpenRequest,
    ProviderOperationFailure, ProviderOperationFuture, ProviderSession, ProviderSessionBackend,
    ProviderSessionState, SessionCloseRequest, SessionLine,
};
use crate::agent_execution::{
    agents::AgentError,
    executions::{ExecutionRequest, ExecutionUpdate},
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
            let line = SessionLine::default();
            Ok(OpenedProviderSession {
                session: ProviderSession::new(
                    id,
                    Arc::new(Connection {
                        seen: self.seen.clone(),
                        line: line.clone(),
                    }),
                    self.capabilities.clone(),
                ),
                events: line.reader(),
            })
        })
    }
}

struct Connection {
    seen: Shared,
    line: SessionLine,
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.stop(&SessionCloseRequest::SessionHandlesDropped);
    }
}

impl Connection {
    fn stop(&self, request: &SessionCloseRequest) -> CleanupReport {
        let (cleanup, ended) = self.line.stop(request);
        if ended {
            lock(&self.seen).closed.push(request.clone());
        }
        cleanup
    }

    /// Do with a turn what the test planned.
    fn begin(&self, line: &mut Line, input: &ExecutionRequest) {
        let id = &input.execution_id;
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
                line.say(id, message(input.user_message.text_str()));
                line.finish(ExecutionOutcome::Completed);
            }
            Conduct::Stalls => line.say(id, message(WORKING)),
            Conduct::Dies => {
                line.end(None, broken(gone));
            }
            Conduct::Malformed => {
                line.end(None, broken(unreadable));
            }
            Conduct::LosesAnswer => {
                line.say(id, message(WORKING));
                line.end(None, broken(gone));
            }
        }
    }
}

impl ProviderSessionBackend for Connection {
    fn prepare_invocation(&self) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async { self.line.live() })
    }

    fn supports_turn_cancel(&self) -> bool {
        true
    }

    fn cancel_turn(&self, id: ExecutionId) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async move {
            let outcome = if lock(&self.seen).finishes {
                ExecutionOutcome::Completed
            } else {
                ExecutionOutcome::Cancelled
            };
            self.line.cancel(&id, outcome)
        })
    }

    fn execute(
        &self,
        input: ProviderInputFuture,
        handoff: NativeExecutionHandoff,
    ) -> ProviderExecutionFuture<'_> {
        Box::pin(self.line.execute(input, handoff, |line, input| {
            self.begin(line, input);
        }))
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
