//! What became of a message: production, which reads whole saved records,
//! against `nessa-agent-core` fed the same steps as they happen.
//!
//! ```text
//! every history the domain accepts -> owed_turn_ids (whole records)
//!                                  -> Messages::owed (step by step), with and without release
//! ```
//!
//! Both answer after every step. `fates.fixture.txt` keeps the answers of the
//! code that decided this before `nessa-agent-core`: one line for each error and
//! each single message, one digest for each longer session. `UPDATE_FATES=1`
//! writes it again.
//!
//! `owed_turn_ids` takes no liveness. It reads a turn this process
//! holds exactly as it reads one with a failed result and no ending, so
//! `Turn::as_a_saved_record` gives it one. A decline whose edge is not
//! saved yet is read as one whose edge is.

mod faults;
mod session;

use faults::{limit, limit_beside_a_retryable_failure, refused, retryable, Settled};
use nessa_agent_core::fate::{Applied, Fate, Outcome};
use nessa_agent_domain::agent_execution::executions::{
    ExecutionOutcome, InvocationStage, Resumption, SchedulingCause,
};
use nessa_agent_engine::agent_execution::agents::{owed_turn_ids, AgentError};
use nessa_agent_engine::agent_execution::sessions::StorageError;
use session::{finished_without_running, snapshot, Event, Mode, Session, State};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet, VecDeque};
use InvocationStage::{Cancelled, Injected, Running, Settled as Ended};
use SchedulingCause::{
    DispatchFailed, Dispatched, ExecutionFailed, ExecutionSettled, Interrupted, NotResumed,
    RunnerStopped, SessionClosed, SteeringInjected, Suspended, TurnStopped, Withdrawn,
};

const FIXTURE: &str = include_str!("fates/fates.fixture.txt");

fn unsaved_after(prior: Settled) -> AgentError {
    AgentError::StorageAfterExecution {
        error: StorageError::Io("disk".into()),
        execution_result: Box::new(prior),
    }
}

fn unaudited(prior: Settled) -> AgentError {
    AgentError::ExecutionObservation {
        error: Box::new(AgentError::AuditFailure),
        execution_result: Some(Box::new(prior)),
    }
}

fn results() -> [Event; 6] {
    [
        Event::Result("done", Ok(ExecutionOutcome::Completed)),
        Event::Result("cancelled", Ok(ExecutionOutcome::Cancelled)),
        Event::Result("retryable", Err(retryable())),
        Event::Result("refused", Err(refused())),
        Event::Result("limit", Err(limit())),
        Event::Result(
            "limit-and-retryable",
            Err(limit_beside_a_retryable_failure()),
        ),
    ]
}

fn every_event() -> Vec<Vec<Event>> {
    let mut events = vec![
        Event::FellBack,
        Event::Edge(Running, Dispatched),
        Event::Edge(Injected, SteeringInjected),
        Event::LaterFailure("-unsaved", unsaved_after),
        Event::LaterFailure("-unaudited", unaudited),
        Event::DeclinePrepared,
        Event::Edge(Cancelled, NotResumed),
        Event::StoppedBeforeItRan,
        Event::Reported,
        Event::ProcessEnded,
        Event::Resumed,
    ];
    events.extend(results());
    events.extend([RunnerStopped, TurnStopped, SessionClosed, Suspended].map(Event::StopAsked));
    events.extend(
        [DispatchFailed, ExecutionSettled, ExecutionFailed].map(|cause| Event::Edge(Ended, cause)),
    );
    events.extend(
        [
            SessionClosed,
            RunnerStopped,
            TurnStopped,
            Withdrawn,
            Suspended,
            Interrupted,
        ]
        .map(|cause| Event::Edge(Cancelled, cause)),
    );
    events.into_iter().map(|event| vec![event]).collect()
}

fn ran_and_ended(result: Event) -> Vec<Event> {
    let done = matches!(result, Event::Result(_, Ok(_)));
    let cause = if done {
        ExecutionSettled
    } else {
        ExecutionFailed
    };
    vec![
        Event::Edge(Running, Dispatched),
        result,
        Event::Edge(Ended, cause),
        Event::ProcessEnded,
    ]
}

fn never_ran(cause: SchedulingCause) -> Vec<Event> {
    vec![Event::Edge(Cancelled, cause), Event::ProcessEnded]
}

fn left_unfinished() -> Vec<Vec<Event>> {
    vec![
        vec![Event::ProcessEnded],
        vec![Event::Edge(Cancelled, Interrupted)],
        never_ran(RunnerStopped),
        vec![
            Event::Edge(Running, Dispatched),
            Event::StopAsked(RunnerStopped),
            Event::ProcessEnded,
        ],
        vec![Event::Resumed],
    ]
}

fn whole_turns() -> Vec<Vec<Event>> {
    let mut turns: Vec<_> = results().into_iter().map(ran_and_ended).collect();
    turns.extend(left_unfinished());
    turns.extend([
        vec![Event::FellBack],
        vec![Event::Edge(Running, Dispatched)],
        vec![Event::Edge(Injected, SteeringInjected), Event::ProcessEnded],
        vec![Event::StopAsked(TurnStopped), Event::ProcessEnded],
        never_ran(Withdrawn),
        vec![Event::DeclinePrepared, Event::Edge(Cancelled, NotResumed)],
    ]);
    turns
}

fn turns_that_differ_to_another_message() -> Vec<Vec<Event>> {
    let [done, _, retryable, _, limit, limit_and_retryable] = results();
    let mut turns = left_unfinished();
    turns.extend([done, retryable, limit, limit_and_retryable].map(ran_and_ended));
    turns
}

struct Bounds {
    modes: Vec<Mode>,
    messages: u8,
    resumes: usize,
    losing: bool,
}

#[derive(Default)]
struct Reached {
    sessions: BTreeMap<String, String>,
    most_kept: usize,
    endings: usize,
    fates: HashSet<Fate>,
}

#[derive(Default)]
struct Explored {
    checked: HashSet<State>,
    reached: Reached,
}

impl Explored {
    fn check(&mut self, session: &mut Session) {
        session.keeps_every_refusal();
        if self.checked.insert(session.state()) {
            session.agrees();
            session.release();
            session.agrees();
        } else {
            session.release();
        }
    }

    fn after(
        &mut self,
        session: &Session,
        root: u8,
        turn: &[Event],
        saved: bool,
    ) -> Option<Session> {
        turn.iter().try_fold(session.clone(), |session, event| {
            let mut after = session.apply(root, event, saved)?;
            self.check(&mut after);
            Some(after)
        })
    }

    fn keep(&mut self, session: &Session) {
        let reached = &mut self.reached;
        reached.most_kept = reached.most_kept.max(session.kept());
        reached.endings += usize::from(session.only_owed_endings());
        let owed: Vec<_> = session
            .owed()
            .iter()
            .map(|id| id.as_str().chars().take(9).collect::<String>())
            .collect();
        reached.fates.extend(session.fates());
        reached.sessions.insert(session.told(), owed.join(","));
    }
}

fn explore(turns: &[Vec<Event>], bounds: &Bounds) -> Reached {
    let mut explored = Explored::default();
    let mut seen = HashSet::new();
    let mut waiting = VecDeque::from([Session::default()]);
    let saved: &[bool] = if bounds.losing {
        &[true, false]
    } else {
        &[true]
    };
    while let Some(session) = waiting.pop_front() {
        let mut next = Vec::new();
        for saved in saved {
            if session.roots() < bounds.messages {
                for mode in &bounds.modes {
                    let mut admitted = session.admit(*mode, *saved);
                    explored.check(&mut admitted);
                    next.push(admitted);
                }
            }
            for root in 0..session.roots() {
                for turn in turns {
                    let resumes = matches!(turn[0], Event::Resumed);
                    if !resumes || session.attempts(root) <= bounds.resumes {
                        next.extend(explored.after(&session, root, turn, *saved));
                    }
                }
            }
        }
        for session in next {
            if seen.insert(session.state()) {
                explored.keep(&session);
                waiting.push_back(session);
            }
        }
    }
    explored.reached
}

fn check_fixture(section: &str, lines: &[String]) {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/application/agent_execution/fates/fates.fixture.txt"
    );
    let head = format!("## {section}\n");
    if std::env::var_os("UPDATE_FATES").is_some() {
        let whole = std::fs::read_to_string(path).unwrap();
        let mut sections: BTreeMap<String, String> = whole
            .split("## ")
            .skip(1)
            .filter_map(|text| text.split_once('\n'))
            .map(|(name, text)| (name.into(), text.into()))
            .collect();
        sections.insert(section.into(), lines.join("\n") + "\n");
        let whole: String = sections
            .iter()
            .map(|(name, text)| format!("## {name}\n{text}"))
            .collect();
        std::fs::write(path, whole).unwrap();
        return;
    }
    let saved = FIXTURE.split_once(&head).expect("section").1;
    let saved: Vec<_> = saved
        .lines()
        .take_while(|line| !line.starts_with("## "))
        .collect();
    assert_eq!(saved, lines, "{section} differs from the saved answers");
}

fn digests(reached: &Reached) -> Vec<String> {
    let mut groups: BTreeMap<&str, Sha256> = BTreeMap::new();
    for (told, owed) in &reached.sessions {
        let first = told.split(' ').next().unwrap();
        let group = groups.entry(first).or_default();
        group.update(format!("{told} -> {owed}\n"));
    }
    groups
        .into_iter()
        .map(|(first, digest)| {
            let digest = digest.finalize();
            let short: String = digest[..8]
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect();
            format!("{first} {short}")
        })
        .collect()
}

#[test]
fn spec_embed_013_every_error_counts_as_it_does_today() {
    let single = faults::single();
    let mut lines = Vec::new();
    for error in &single {
        let owed = error.leaves_work_owed();
        let limit = error.blocks_immediate_resume();
        lines.push(format!("{error:?} owed={owed} limit={limit}"));
    }
    check_fixture("one error", &lines);

    let kinds = [
        retryable(),
        refused(),
        limit(),
        limit_beside_a_retryable_failure(),
    ];
    let pairs = |outer: &[AgentError], inner: &[AgentError]| -> Vec<AgentError> {
        outer
            .iter()
            .flat_map(|first| inner.iter().map(move |second| (first, second)))
            .flat_map(|(first, second)| {
                let mut both = faults::nested(first, second);
                both.extend(faults::nested(second, first));
                both
            })
            .collect()
    };
    let twice = pairs(&kinds, &kinds);
    let thrice = pairs(&twice, &kinds);
    for error in single.iter().chain(&twice).chain(&thrice) {
        let told = faults::outcome(&Err(error.clone()));
        let Outcome::Failed(faults) = told else {
            panic!("an error is a failure")
        };
        assert_eq!(
            faults.can_be_retried(),
            error.leaves_work_owed(),
            "{error:?}"
        );
        assert_eq!(
            faults.is_limit(),
            error.blocks_immediate_resume(),
            "{error:?}"
        );
        assert_eq!(
            faults.is_limit(),
            error.usage_limit().is_some(),
            "{error:?}"
        );
    }
}

fn alone(resumes: usize, losing: bool) -> Bounds {
    Bounds {
        modes: Mode::ALL.into(),
        messages: 1,
        resumes,
        losing,
    }
}

#[test]
fn spec_embed_006_nothing_follows_a_no_when_steps_are_lost() {
    let reached = explore(&every_event(), &alone(1, true));
    let not_applied = |fate: &&Fate| fate.applied() == Applied::No;
    assert!(reached.fates.iter().any(|fate| not_applied(&fate)));
}

#[test]
fn spec_embed_013_one_message_and_its_resumes_answer_as_today() {
    let most = usize::try_from(Resumption::MAX_RESUMES).unwrap();
    let reached = explore(&every_event(), &alone(most, false));
    let sooner = explore(&every_event(), &alone(most - 1, false));
    assert_eq!(reached.fates, sooner.fates);
    println!("one message: {} sessions", reached.sessions.len());
    assert!(reached.endings > 0);
    let mut endings: BTreeMap<&str, (Vec<&str>, usize)> = BTreeMap::new();
    for (told, owed) in &reached.sessions {
        let (steps, result) = told.rsplit_once('=').unwrap();
        let ending = endings.entry(steps).or_default();
        if owed.is_empty() {
            ending.1 += 1;
        } else {
            ending.0.push(result);
        }
    }
    let lines: Vec<_> = endings
        .into_iter()
        .map(|(steps, (owed, not))| format!("{steps} owed=[{}] not={not}", owed.join(" ")))
        .collect();
    check_fixture("one message", &lines);
}

fn compare_sessions(section: &str, turns: &[Vec<Event>], bounds: &Bounds) {
    let reached = explore(turns, bounds);
    println!(
        "{section}: {} sessions, {} kept",
        reached.sessions.len(),
        reached.most_kept
    );
    check_fixture(section, &digests(&reached));
}

fn between_two(resumes: usize) -> Bounds {
    Bounds {
        modes: vec![Mode::Immediate, Mode::Queued, Mode::SteeredIntoATurn],
        messages: 2,
        resumes,
        losing: false,
    }
}

fn between_three(resumes: usize) -> Bounds {
    Bounds {
        modes: vec![Mode::Queued],
        messages: 3,
        resumes,
        losing: false,
    }
}

#[test]
fn spec_embed_013_two_messages_answer_as_today() {
    compare_sessions("two messages", &whole_turns(), &between_two(1));
}

#[test]
fn spec_embed_013_long_mixed_sessions_answer_as_today() {
    let mut events = every_event();
    events.extend(whole_turns());
    let mut explored = Explored::default();
    let mut random = 2634_u64;
    let mut pick = |bound: usize| {
        random ^= random << 13;
        random ^= random >> 7;
        random ^= random << 17;
        usize::try_from(random % u64::try_from(bound).unwrap()).unwrap()
    };
    for _ in 0..300 {
        let mut session = Session::default();
        for _ in 0..60 {
            let roots = session.roots();
            if roots == 0 || (roots < 6 && pick(6) == 0) {
                session = session.admit(Mode::ALL[pick(Mode::ALL.len())], true);
                explored.check(&mut session);
                continue;
            }
            let root = u8::try_from(pick(usize::from(roots))).unwrap();
            let turn = &events[pick(events.len())];
            let spent = session.attempts(root) > usize::try_from(Resumption::MAX_RESUMES).unwrap();
            if !(spent && matches!(turn[0], Event::Resumed)) {
                session = explored
                    .after(&session, root, turn, true)
                    .unwrap_or(session);
            }
        }
    }
    println!("long mixed sessions: {} states", explored.checked.len());
    assert!(explored.checked.len() > 2000);
}

#[test]
fn spec_embed_013_three_messages_answer_as_today() {
    let turns = turns_that_differ_to_another_message();
    compare_sessions("three messages", &turns, &between_three(0));
}

#[test]
#[ignore = "takes minutes: run it when nessa-agent-core or resumption.rs changes"]
fn spec_embed_013_two_messages_resumed_twice_answer_as_today() {
    compare_sessions(
        "two messages resumed twice",
        &whole_turns(),
        &between_two(2),
    );
}

#[test]
#[ignore = "takes minutes: run it when nessa-agent-core or resumption.rs changes"]
fn spec_embed_013_three_messages_resumed_answer_as_today() {
    let turns = turns_that_differ_to_another_message();
    compare_sessions("three messages resumed", &turns, &between_three(1));
}

#[test]
fn spec_embed_014_a_record_that_contradicts_itself_is_never_sent_again() {
    assert!(owed_turn_ids(&snapshot(
        vec![finished_without_running()],
        std::iter::empty()
    ))
    .is_empty());
}
