use super::faults::{outcome, Settled};
use nessa_agent_core::fate::{Applied, Cause, Fate, Outcome, Owing, Sent, Step};
use nessa_agent_core::messages::Messages;
use nessa_agent_domain::agent_execution::{
    executions::{
        ExecutionId, ExecutionOutcome, Initiation, InvocationHistory, InvocationKind,
        InvocationStage, QueueMutation, Resumption, SchedulingCause, SchedulingInitiator,
        SchedulingTransition, SubmissionMode,
    },
    prompts::{PromptText, UserMessage},
    sessions::{ExecutionSessionId, ProviderContext, SessionId},
};
use nessa_agent_engine::agent_execution::{
    agents::{ended_turns, resumed_turn_id, AgentError},
    executions::ExecutionRequest,
    permissions::ActionContext,
    providers::{ExecutionReport, ProviderIdentity, ProviderSessionState},
    sessions::{
        InvocationCancellationEvent, InvocationRecord, InvocationSchedulingEvent,
        QueueHistoryRecord, SessionSnapshot, SubmissionAcknowledgement,
    },
};
use nessa_agent_ports::agent_execution::agents::saved_turns::{self, message_record};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Mode {
    Immediate,
    Queued,
    BoundarySteering,
    SteeredWhileIdle,
    SteeredIntoATurn,
}

impl Mode {
    pub(super) const ALL: [Self; 5] = [
        Self::Immediate,
        Self::Queued,
        Self::BoundarySteering,
        Self::SteeredWhileIdle,
        Self::SteeredIntoATurn,
    ];

    fn submission(self) -> SubmissionMode {
        match self {
            Self::Immediate => SubmissionMode::Immediate,
            Self::Queued => SubmissionMode::Queued,
            Self::BoundarySteering => SubmissionMode::BoundarySteering,
            Self::SteeredWhileIdle | Self::SteeredIntoATurn => SubmissionMode::Steering,
        }
    }

    fn sent(self) -> Sent {
        match self {
            Self::Immediate => Sent::Immediate,
            Self::SteeredIntoATurn => Sent::IntoRunningTurn,
            _ => Sent::Queued,
        }
    }
}

#[derive(Clone, Debug)]
pub(super) enum Event {
    FellBack,
    Edge(InvocationStage, SchedulingCause),
    StopAsked(SchedulingCause),
    Reported,
    Result(&'static str, Settled),
    LaterFailure(&'static str, fn(Settled) -> AgentError),
    DeclinePrepared,
    StoppedBeforeItRan,
    ProcessEnded,
    Resumed,
}

#[derive(Clone, Debug)]
struct Turn {
    root: u8,
    mode: Mode,
    fell_back: bool,
    declined: bool,
    live: bool,
    result: &'static str,
    later: &'static str,
    record: InvocationRecord,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Session {
    turns: Vec<Turn>,
    everything: Messages<u8>,
    released: Messages<u8>,
    roots: u8,
    unsaved: Vec<u8>,
    refused: Vec<u8>,
}

pub(super) type State = (String, Vec<Option<Fate>>, Vec<u8>, Vec<u8>);

fn caller() -> ActionContext {
    ActionContext::new("person", "test", "request").unwrap()
}

fn cause(cause: SchedulingCause) -> Cause {
    match cause {
        SchedulingCause::Suspended | SchedulingCause::Interrupted => Cause::Restart,
        SchedulingCause::ExecutionFailed | SchedulingCause::DispatchFailed => Cause::Failed,
        SchedulingCause::RunnerStopped => Cause::RunnerStopped,
        SchedulingCause::TurnStopped | SchedulingCause::SessionClosed => Cause::Stopped,
        _ => Cause::Final,
    }
}

fn initiator(cause: SchedulingCause) -> SchedulingInitiator {
    match cause {
        SchedulingCause::Submitted
        | SchedulingCause::SessionClosed
        | SchedulingCause::Withdrawn
        | SchedulingCause::Suspended
        | SchedulingCause::NotResumed => SchedulingInitiator::Caller,
        _ => SchedulingInitiator::Automatic,
    }
}

fn append(
    record: &mut InvocationRecord,
    stage: InvocationStage,
    cause: SchedulingCause,
    target: Option<ExecutionId>,
) -> bool {
    let kind = match record.submission {
        SubmissionMode::Queued => InvocationKind::Queued,
        _ => InvocationKind::Steering,
    };
    let before = record.scheduling.last().map(|edge| edge.stage);
    let by = initiator(cause);
    if SchedulingTransition::new(kind, target.clone(), before, stage, cause, by).is_err() {
        return false;
    }
    record.scheduling.push(InvocationSchedulingEvent {
        kind,
        target,
        before,
        stage,
        cause,
        actor: (by == SchedulingInitiator::Caller).then(caller),
        steering_failure: None,
        at_ms: None,
    });
    true
}

fn accepted_by_the_domain(record: &InvocationRecord) -> bool {
    let mut history =
        InvocationHistory::new(record.request.execution_id.clone(), record.submission);
    let cancelled = record.cancellation.as_ref();
    cancelled.is_none_or(|stop| {
        history
            .record_cancellation(stop.cancellation().unwrap())
            .is_ok()
    }) && record
        .scheduling
        .iter()
        .all(|edge| history.schedule(edge.transition().unwrap()).is_ok())
        && record.local_cancellation.as_ref().is_none_or(|stop| {
            history
                .record_local_cancellation(stop.cancellation().unwrap())
                .is_ok()
        })
        && record.provider_report.as_ref().is_none_or(|report| {
            let result = report.provider_result();
            history
                .record_provider_result(
                    result.map(|result| result.as_ref().copied().map_err(|_| ())),
                )
                .is_ok()
        })
        && record
            .local_outcome
            .is_none_or(|outcome| history.record_local_outcome(outcome).is_ok())
        && record.result.as_ref().is_none_or(|result| {
            history
                .record_local_result(result.as_ref().copied().map_err(|_| ()))
                .is_ok()
        })
}

const NOTICES: [&str; 4] = [
    "[Nessa restarted while you were working on this request, so your last turn was cut off before it finished. Some of it may already be done: check the current state before repeating any step, then carry on. If the work is already finished, say so and stop.]\n\nThe request was:\n\n",
    "[Nessa restarted before this message reached you, so it is sent again now. Check the current state first: earlier work may have changed it.]\n\n",
    "[Your last turn on this request ended early because the agent failed, so it is sent again now. Some of it may already be done: check the current state before repeating any step, then carry on. If the work is already finished, say so and stop.]\n\nThe request was:\n\n",
    "[This message did not reach you because the agent failed before it could, so it is sent again now. Check the current state first: earlier work may have changed it.]\n\n",
];

fn dispatched(record: &InvocationRecord) -> bool {
    record
        .scheduling
        .iter()
        .any(|edge| edge.stage == InvocationStage::Running)
}

fn record(id: ExecutionId, text: String, mode: Mode) -> InvocationRecord {
    let mut record = InvocationRecord {
        decline: None,
        cancellation_delivery: None,
        resumed_from: None,
        target_event_offset: None,
        submission: mode.submission(),
        request: ExecutionRequest {
            execution_id: id,
            user_message: UserMessage::new(
                Some(PromptText::new(text).unwrap()),
                Vec::new(),
                Vec::new(),
                Vec::new(),
            )
            .unwrap(),
            estimated_input_tokens: 1,
            reserved_output_tokens: 1,
        },
        actor: caller(),
        initiation: Initiation::owner(),
        host_facts: None,
        notes: Vec::new(),
        handoff: None,
        acknowledgement: SubmissionAcknowledgement::Pending,
        events: Vec::new(),
        scheduling: Vec::new(),
        provider_report: None,
        local_cancellation: None,
        stop_asked: None,
        local_outcome: None,
        cancellation: None,
        result: None,
    };
    let target = (mode == Mode::SteeredIntoATurn).then(|| ExecutionId::new("running").unwrap());
    if mode != Mode::Immediate {
        assert!(append(
            &mut record,
            InvocationStage::Queued,
            SchedulingCause::Submitted,
            target
        ));
    }
    record
}

/// `turns` as one saved session whose queue took in `queued`.
pub(super) fn snapshot<'a>(
    turns: Vec<InvocationRecord>,
    queued: impl Iterator<Item = &'a ExecutionId>,
) -> SessionSnapshot {
    SessionSnapshot {
        model_change: None,
        current_configuration: None,
        id: SessionId::new("session").unwrap(),
        provider: ProviderIdentity::new("provider", "model", "").unwrap(),
        provider_context: ProviderContext::recorded_after(
            ExecutionSessionId::new("provider").unwrap(),
            0,
        ),
        invocations: turns,
        queue_history: queued
            .map(|id| QueueHistoryRecord {
                mutation: QueueMutation::Admitted {
                    id: id.clone(),
                    kind: InvocationKind::Steering,
                },
                actor: Some(caller()),
                scheduling_length: Some(1),
            })
            .collect(),
        lease: None,
        handoffs: Vec::new(),
        plan: None,
        earlier_plans: Vec::new(),
        turn_outcomes: Vec::new(),
        posts: None,
        notes: Vec::new(),
    }
}

impl Turn {
    fn ended(&self) -> bool {
        self.record.scheduling.last().is_some_and(|edge| {
            !matches!(
                edge.stage,
                InvocationStage::Queued | InvocationStage::Running
            )
        })
    }

    fn awaits_its_ending(&self) -> bool {
        let last = self.record.scheduling.last();
        self.declined && last.is_some_and(|edge| edge.cause != SchedulingCause::NotResumed)
    }

    fn told(&self, attempts: usize) -> String {
        let edges: Vec<_> = self
            .record
            .scheduling
            .iter()
            .skip(1)
            .map(|edge| format!("{:?}", edge.cause))
            .collect();
        let stop = self.record.local_cancellation.as_ref();
        let stop = stop.map_or(String::new(), |stop| format!("!{:?}", stop.cause));
        let flag = |set: bool, text: &'static str| if set { text } else { "" };
        format!(
            "{}{:?}#{attempts}:{}{stop}={}{}{}{}{}{}",
            self.root,
            self.mode,
            edges.join(">"),
            self.result,
            self.later,
            flag(self.fell_back, "+fell-back"),
            flag(self.record.cancellation.is_some(), "+never-ran"),
            flag(self.declined, "+declined"),
            flag(self.live, "+live"),
        )
    }

    fn told_once_resumed(&self) -> String {
        format!("{}resumed{}", self.root, u8::from(dispatched(&self.record)))
    }

    fn as_a_saved_record(&self) -> InvocationRecord {
        let mut record = self.record.clone();
        if self.declined && record.scheduling.last().unwrap().cause != SchedulingCause::NotResumed {
            let target = record.scheduling[0].target.clone();
            assert!(append(
                &mut record,
                InvocationStage::Cancelled,
                SchedulingCause::NotResumed,
                target,
            ));
        }
        record
    }
}

pub(super) fn finished_without_running() -> InvocationRecord {
    let id = ExecutionId::new("impossible").unwrap();
    let mut record = record(id, "do it".into(), Mode::Queued);
    record.result = Some(Ok(ExecutionOutcome::Completed));
    assert!(append(
        &mut record,
        InvocationStage::Cancelled,
        SchedulingCause::Interrupted,
        None
    ));
    assert!(!accepted_by_the_domain(&record));
    record
}

impl Session {
    pub(super) fn roots(&self) -> u8 {
        self.roots
    }

    pub(super) fn admit(&self, mode: Mode, saved: bool) -> Self {
        let mut next = self.clone();
        let root = next.roots;
        next.roots += 1;
        next.turns.push(Turn {
            root,
            mode,
            fell_back: false,
            declined: false,
            live: true,
            result: "nothing",
            later: "",
            record: record(
                ExecutionId::new(format!("message-{root}")).unwrap(),
                "do it".into(),
                mode,
            ),
        });
        next.everything.admit(root, mode.sent(), saved).unwrap();
        next.released.admit(root, mode.sent(), saved).unwrap();
        next.note(root, saved);
        next
    }

    fn note(&mut self, root: u8, saved: bool) {
        if !saved && !self.unsaved.contains(&root) {
            self.unsaved.push(root);
        }
    }

    pub(super) fn attempts(&self, root: u8) -> usize {
        self.turns.iter().filter(|turn| turn.root == root).count()
    }

    fn saved(&self) -> SessionSnapshot {
        let taken_in = self.turns.iter().filter(|turn| turn.fell_back);
        snapshot(
            self.turns.iter().map(Turn::as_a_saved_record).collect(),
            taken_in.map(|turn| &turn.record.request.execution_id),
        )
    }

    pub(super) fn owed(&self) -> Vec<ExecutionId> {
        let found = self.found_by(&self.everything);
        found.into_iter().map(|(id, _)| id).collect()
    }

    fn found_by(&self, messages: &Messages<u8>) -> Vec<(ExecutionId, Owing)> {
        let live = self.live();
        messages
            .owed(|root| live.contains(root))
            .into_iter()
            .map(|owed| {
                let turn = &self.turns[usize::try_from(owed.position).unwrap()];
                assert_eq!(turn.root, *owed.id);
                (turn.record.request.execution_id.clone(), owed.owing)
            })
            .collect()
    }

    pub(super) fn apply(&self, root: u8, event: &Event, saved: bool) -> Option<Self> {
        let index = self.turns.iter().rposition(|turn| turn.root == root)?;
        let mut next = self.clone();
        let step = next.change(index, event)?;
        let resumes = matches!(event, Event::Resumed);
        if step.is_some() || resumes {
            next.note(root, saved);
        }
        if let Some(step) = step {
            let expected = next.everything.step(&root, step, saved);
            assert!(expected.is_ok(), "{step:?} refused after {}", self.told());
            next.released.step(&root, step, saved).unwrap();
        }
        if resumes {
            next.everything.resume(&root, saved).unwrap();
            next.released.resume(&root, saved).unwrap();
        }
        Some(next)
    }

    fn change(&mut self, index: usize, event: &Event) -> Option<Option<Step>> {
        let owed_now = self
            .owed()
            .contains(&self.turns[index].record.request.execution_id);
        let turn = &mut self.turns[index];
        let ended = turn.ended();
        match event {
            Event::ProcessEnded => {
                if !turn.live {
                    return None;
                }
                turn.live = false;
                Some(None)
            }
            Event::FellBack => {
                let open = turn.mode == Mode::SteeredIntoATurn && !turn.fell_back && !ended;
                if !open || !turn.live || dispatched(&turn.record) {
                    return None;
                }
                turn.fell_back = true;
                Some(Some(Step::NotTaken))
            }
            Event::StoppedBeforeItRan => {
                let fresh = turn.record.cancellation.is_none() && turn.record.result.is_none();
                if turn.mode != Mode::Immediate || !turn.live || !fresh {
                    return None;
                }
                turn.record.cancellation = Some(InvocationCancellationEvent {
                    cause: SchedulingCause::SessionClosed,
                    actor: Some(caller()),
                });
                accepted_by_the_domain(&turn.record).then_some(Some(Step::NotTaken))
            }
            Event::StopAsked(asked) => {
                let known = turn.record.local_cancellation.is_some();
                if !turn.live || known {
                    return None;
                }
                turn.record.local_cancellation = Some(InvocationCancellationEvent {
                    cause: *asked,
                    actor: (initiator(*asked) == SchedulingInitiator::Caller).then(caller),
                });
                accepted_by_the_domain(&turn.record).then_some(Some(Step::StopAsked(cause(*asked))))
            }
            Event::Reported => {
                let first = turn.record.result.is_none() && turn.record.provider_report.is_none();
                if !turn.live || !first || !dispatched(&turn.record) {
                    return None;
                }
                turn.record.provider_report = Some(ExecutionReport::new(
                    Some(Ok(ExecutionOutcome::Completed)),
                    None,
                    ProviderSessionState::Usable,
                ));
                turn.result = "reported";
                accepted_by_the_domain(&turn.record)
                    .then_some(Some(Step::Result(Outcome::Finished)))
            }
            Event::Result(name, result) => {
                let first = turn.record.result.is_none();
                let reported = turn.record.provider_report.is_some();
                if !turn.live || !first || (reported && *result != Ok(ExecutionOutcome::Completed))
                {
                    return None;
                }
                turn.record.result = Some(result.clone());
                turn.record.local_outcome = result.as_ref().ok().copied();
                turn.result = name;
                accepted_by_the_domain(&turn.record)
                    .then(|| (!reported).then(|| Step::Result(outcome(result))))
            }
            Event::LaterFailure(name, wrap) => {
                let prior = turn.record.result.clone()?;
                if !turn.live || !turn.later.is_empty() {
                    return None;
                }
                let result = Err(wrap(prior));
                let step = Step::Result(outcome(&result));
                turn.record.result = Some(result);
                turn.later = name;
                accepted_by_the_domain(&turn.record).then_some(Some(step))
            }
            Event::DeclinePrepared => {
                if turn.declined || !ended || !owed_now {
                    return None;
                }
                turn.declined = true;
                Some(Some(Step::Declined))
            }
            Event::Resumed => {
                if !ended || !owed_now {
                    return None;
                }
                self.add_successor(index);
                Some(None)
            }
            Event::Edge(stage, why) => {
                let after_its_ending = *why == SchedulingCause::NotResumed;
                let allowed = if after_its_ending {
                    (ended && (turn.declined || owed_now)) || (!turn.live && owed_now)
                } else if turn.live {
                    !ended && *why != SchedulingCause::Interrupted
                } else {
                    !ended && owed_now
                };
                let steered = turn.mode == Mode::SteeredIntoATurn;
                let runs = *stage == InvocationStage::Running;
                let joins = *stage == InvocationStage::Injected;
                let delivered_twice =
                    steered && ((runs && !turn.fell_back) || (joins && turn.fell_back));
                if !allowed
                    || delivered_twice
                    || (runs || joins) && (!turn.live || turn.record.result.is_some())
                {
                    return None;
                }
                let target = turn.record.scheduling.first()?.target.clone();
                if !append(&mut turn.record, *stage, *why, target)
                    || !accepted_by_the_domain(&turn.record)
                {
                    return None;
                }
                Some(Some(match stage {
                    InvocationStage::Running => Step::Dispatched,
                    InvocationStage::Injected => Step::Joined,
                    _ => Step::Ended(cause(*why)),
                }))
            }
        }
    }

    fn add_successor(&mut self, index: usize) {
        let source = &self.turns[index];
        let id = Resumption::of(&source.record.request.execution_id)
            .successor()
            .unwrap();
        let mut text = source.record.request.user_message.text_str();
        let mut given = dispatched(&source.record);
        for (position, notice) in NOTICES.iter().enumerate() {
            if let Some(rest) = text.strip_prefix(notice) {
                text = rest;
                given |= position % 2 == 0;
            }
        }
        let failed = source
            .record
            .scheduling
            .last()
            .unwrap()
            .cause
            .stopped_by_failure();
        let notice = NOTICES[usize::from(failed) * 2 + usize::from(!given)];
        let mut successor = record(id.clone(), format!("{notice}{text}"), Mode::Queued);
        successor.resumed_from = Some(source.record.request.execution_id.clone());
        let source = source.record.request.execution_id.clone();
        self.turns.push(Turn {
            root: self.turns[index].root,
            mode: Mode::Queued,
            fell_back: false,
            declined: false,
            live: true,
            result: "nothing",
            later: "",
            record: successor,
        });
        let history: Vec<_> = self.turns.iter().map(|turn| turn.record.clone()).collect();
        assert_eq!(resumed_turn_id(&history, &source), Some(id));
    }

    pub(super) fn release(&mut self) {
        let live = self.live();
        self.released.release(|root| live.contains(root));
        self.keeps_only_what_can_matter(&live);
    }

    fn first(&self, root: u8) -> usize {
        self.turns
            .iter()
            .position(|turn| turn.root == root)
            .unwrap()
    }

    fn newest(&self, root: u8) -> usize {
        self.turns
            .iter()
            .rposition(|turn| turn.root == root)
            .unwrap()
    }

    fn moved_on(&self, root: u8) -> bool {
        self.everything.fate(&root).unwrap().moved_on(false)
    }

    fn moved_on_for_good(&self, root: u8) -> bool {
        let newest = &self.turns[self.newest(root)];
        dispatched(&self.turns[self.first(root)].record)
            || ((!newest.live || newest.ended()) && self.moved_on(root))
    }

    fn keeps_only_what_can_matter(&self, live: &[u8]) {
        let owed = self.released.owed(|_| false);
        let owed: Vec<_> = owed.iter().map(|owed| *owed.id).collect();
        let past = (0..self.roots).rfind(|root| self.moved_on_for_good(*root));
        let limit = (0..self.roots)
            .rfind(|root| self.moved_on(*root))
            .filter(|root| self.everything.fate(root).unwrap().hit_a_limit());
        let ran = (0..self.roots).rfind(|root| {
            let mut turns = self.turns.iter().filter(|turn| turn.root == *root);
            turns.any(|turn| dispatched(&turn.record) || turn.mode == Mode::Immediate)
        });
        for root in 0..self.roots {
            let Some(fate) = self.released.fate(&root) else {
                continue;
            };
            let (first, newest) = (self.first(root), self.newest(root));
            let queued_later = (root + 1..self.roots).any(|later| {
                self.first(later) > newest && self.turns[self.first(later)].mode != Mode::Immediate
            });
            let overtaken = past.is_some_and(|past| self.first(past) > newest)
                || (newest > first && queued_later);
            let held = limit.is_some_and(|limit| newest > self.first(limit));
            let waits = held || live.iter().any(|later| *later > root);
            let left_behind = ran == Some(root)
                && (0..root).any(|earlier| {
                    let turn = &self.turns[self.newest(earlier)];
                    self.released.fate(&earlier).is_some()
                        && turn.mode == Mode::SteeredIntoATurn
                        && !dispatched(&turn.record)
                });
            let explained = past == Some(root)
                || left_behind
                || live.contains(&root)
                || owed.contains(&root)
                || self.turns[newest].awaits_its_ending()
                || (!overtaken && waits && fate.owing(false, false).is_some());
            assert!(explained, "message {root} is kept: {}", self.told());
        }
    }

    pub(super) fn agrees(&self) {
        let saved = self.saved();
        let live = self.live();
        let held = |id: &ExecutionId| {
            let mut turns = self.turns.iter();
            let turn = turns.find(|turn| turn.record.request.execution_id == *id);
            turn.is_some_and(|turn| live.contains(&turn.root))
        };
        let read: Vec<_> = saved_turns::owed(&saved, held)
            .into_iter()
            .map(|owed| {
                let turn = &saved.invocations[owed.index];
                (turn.request.execution_id.clone(), owed.owing)
            })
            .collect();
        for messages in [&self.everything, &self.released] {
            assert_eq!(self.found_by(messages), read, "{}", self.told());
        }
        if live.is_empty() {
            let again = |(id, owing): (_, _)| matches!(owing, Owing::Resume { .. }).then_some(id);
            let resumable: Vec<_> = read.into_iter().filter_map(again).collect();
            assert_eq!(ended_turns(&saved).resumable, resumable, "{}", self.told());
        }
        self.each_message_is_told_as_it_is(&saved);
    }

    /// `message_record` reads one message of the whole records, from any of its
    /// turns. It may know less than the steps did, and then says `Unknown`.
    fn each_message_is_told_as_it_is(&self, saved: &SessionSnapshot) {
        let live = self.live();
        for turn in self.turns.iter().filter(|turn| !live.contains(&turn.root)) {
            let told = message_record(saved, &turn.record.request.execution_id).unwrap();
            let fate = self.everything.fate(&turn.root).unwrap();
            if told.applied == Applied::No && !self.unsaved.contains(&turn.root) {
                assert_eq!(fate.applied(), Applied::No, "{}", self.told());
            }
            if self.roots == 1 {
                let owed = fate.owing(false, false).is_some();
                assert_eq!(told.owed, owed, "{}", self.told());
            }
        }
    }

    pub(super) fn keeps_every_refusal(&mut self) {
        for root in 0..self.roots {
            let fate = self.everything.fate(&root).unwrap();
            let is_owed = fate.owing(false, false).is_some();
            let unsaved = self.unsaved.contains(&root);
            if fate.applied() == Applied::No {
                assert!(!is_owed && !unsaved, "{}", self.told());
                if !self.refused.contains(&root) {
                    self.refused.push(root);
                }
            }
            if self.refused.contains(&root) {
                let given = self
                    .turns
                    .iter()
                    .any(|turn| turn.root == root && dispatched(&turn.record));
                assert!(!is_owed && !given, "{}", self.told());
            }
        }
    }

    fn live(&self) -> Vec<u8> {
        (0..self.roots)
            .filter(|root| {
                self.turns
                    .iter()
                    .rfind(|turn| turn.root == *root)
                    .is_some_and(|turn| turn.live)
            })
            .collect()
    }

    pub(super) fn fates(&self) -> Vec<Fate> {
        let fate = |root| self.everything.fate(&root).copied().unwrap();
        (0..self.roots).map(fate).collect()
    }

    pub(super) fn kept(&self) -> usize {
        self.released.kept()
    }

    pub(super) fn only_owed_endings(&self) -> bool {
        self.everything
            .owed(|_| false)
            .iter()
            .any(|owed| owed.owing == Owing::Ending)
    }

    pub(super) fn told(&self) -> String {
        let told: Vec<_> = self
            .turns
            .iter()
            .enumerate()
            .filter_map(|(index, turn)| {
                let of_the_same = |other: &Turn| other.root == turn.root;
                let newest = !self.turns[index + 1..].iter().any(of_the_same);
                let first = !self.turns[..index].iter().any(of_the_same);
                match (newest, first) {
                    (true, _) => Some(turn.told(self.attempts(turn.root))),
                    (false, true) => Some(turn.told_once_resumed()),
                    (false, false) => None,
                }
            })
            .collect();
        told.join(" ")
    }

    pub(super) fn state(&self) -> State {
        let kept = |root| self.released.fate(&root).copied();
        (
            self.told(),
            (0..self.roots).map(kept).collect(),
            self.unsaved.clone(),
            self.refused.clone(),
        )
    }
}
