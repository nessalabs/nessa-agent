//! What a program that embeds an agent sees through its handles.
mod dropping;
mod fixtures;
mod hosting;
mod reading;
mod recovery;
mod reviews;
mod settings;
mod steering;
mod waiting;

use self::fixtures::{Asking, Audit, Broken, NeverOpens, Release, Stopping, Storage};
use super::support::{
    capabilities, capabilities_within, close_action, AgentProvider, ExecutionOutcome,
    PermissionOptionId, Resumed, SessionId, SessionManager, TokenLimits,
};
use nessa_agent_domain::agent_execution::{executions::SchedulingCause, questions::QuestionChoice};
use nessa_agent_engine::{
    agent_execution::{
        providers::stand_in::{Conduct, StandInAgent, WORKING},
        sessions::{RuntimeMessageCommitClock, SessionStorage, StorageError},
    },
    handles::{
        Actor, Agent, AgentParts, Applied, Close, CloseError, EvidenceFault, InputRefusal,
        Leftover, NewTurn, Permission, ProviderFault, Question, Review, ReviewError, SendError,
        StartError, StartFault, Turn, TurnError, TurnEvent, TurnFault,
    },
};
use std::{
    future::Future,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};

struct Host {
    storage: Arc<Storage>,
    audit: Arc<Audit>,
}

impl Host {
    fn new() -> Self {
        Self {
            storage: Arc::default(),
            audit: Arc::default(),
        }
    }

    async fn try_parts(&self, provider: Arc<dyn AgentProvider>) -> Result<AgentParts, StartError> {
        let session = SessionManager::open(
            Some(SessionId::new("conversation").unwrap()),
            self.storage.clone() as Arc<dyn SessionStorage>,
            Arc::new(RuntimeMessageCommitClock::new()),
        );
        Ok(AgentParts {
            provider,
            session: session.await?,
            audit: self.audit.clone(),
            actor: Actor::new("owner", "test").unwrap(),
            models: None,
            hooks: Vec::new(),
            lifetime: None,
        })
    }

    async fn parts(&self, provider: Arc<dyn AgentProvider>) -> AgentParts {
        self.try_parts(provider).await.unwrap()
    }

    async fn try_open(&self, provider: Arc<dyn AgentProvider>) -> Result<Agent, StartError> {
        Agent::open(self.try_parts(provider).await?).await
    }

    async fn open(&self, provider: impl AgentProvider + 'static) -> Agent {
        Agent::open(self.parts(Arc::new(provider)).await)
            .await
            .unwrap()
    }

    async fn start(&self, provider: impl AgentProvider + 'static) -> Agent {
        let agent = self.open(provider).await;
        within(agent.start()).await.unwrap();
        agent
    }

    /// Why the saved turn ended, and who asked for that.
    async fn saved_ending(&self, turn: &str) -> (SchedulingCause, Option<String>) {
        let session = SessionId::new("conversation").unwrap();
        let saved = self.storage.open(session).await.unwrap().load().await;
        let saved = saved.unwrap();
        let mut turns = saved.snapshot().unwrap().invocations.iter();
        let turn = turns.find(|record| record.request.execution_id.as_str() == turn);
        let ending = turn.unwrap().scheduling.last().unwrap();
        let actor = ending.actor.as_ref();
        (ending.cause, actor.map(|actor| actor.principal_id().into()))
    }

    /// Resume the one turn the session owes, as a host does, and wait for its end.
    async fn resume_owed(&self) {
        let parts = self.parts(Arc::new(stand_in([]))).await;
        let agent = super::support::attached_agent(parts.provider, parts.session);
        let agent = agent.await.unwrap();
        let owed = agent.owed_turns().await;
        let [owed] = owed.as_slice() else {
            panic!("{} turns are owed", owed.len());
        };
        let resumed = agent.resume_turn(owed, close_action()).await.unwrap();
        let Resumed::Continued(admission) = resumed else {
            panic!("the turn is owed");
        };
        let ended = within(admission.wait()).await;
        assert_eq!(ended, Ok(ExecutionOutcome::Completed));
        within(agent.close(close_action())).await.unwrap();
    }
}

fn stand_in(conducts: impl IntoIterator<Item = Conduct>) -> StandInAgent {
    StandInAgent::new(capabilities()).then(conducts)
}

async fn within<T>(work: impl Future<Output = T>) -> T {
    tokio::time::timeout(Duration::from_secs(20), work)
        .await
        .expect("it ends")
}

async fn read(turn: &mut Turn) -> Vec<TurnEvent> {
    let mut events = Vec::new();
    while let Some(event) = within(turn.next()).await {
        events.push(event);
    }
    events
}

fn text(words: &str) -> TurnEvent {
    TurnEvent::Text(words.into())
}

async fn working(turn: &mut Turn) {
    assert_eq!(within(turn.next()).await, Some(text(WORKING)));
}

#[tokio::test]
async fn spec_embed_009_turns_are_read_apart() {
    let agent = Host::new().start(stand_in([])).await;
    let mut first = agent.send("one").await.unwrap();
    let mut second = agent.send(NewTurn::new("two").id("second")).await.unwrap();
    assert_eq!(second.id(), "second");
    assert_ne!(first.id(), second.id());
    assert_eq!(
        within(second.result()).await,
        Ok(ExecutionOutcome::Completed)
    );
    assert_eq!(read(&mut second).await, [text("two")]);
    assert_eq!(read(&mut first).await, [text("one")]);
    assert_eq!(within(first.next()).await, None);
    assert_eq!(
        within(first.result()).await,
        Ok(ExecutionOutcome::Completed)
    );
}

#[tokio::test]
async fn spec_embed_009_a_message_sent_again_joins_its_turn() {
    let program = Arc::new(stand_in([Conduct::Stalls]));
    let host = Host::new();
    let agent = Agent::open(host.parts(program.clone()).await)
        .await
        .unwrap();
    within(agent.start()).await.unwrap();
    let message = || NewTurn::new("hello").id("once");
    let mut turn = agent.send(message()).await.unwrap();
    working(&mut turn).await;
    let mut again = agent.send(message()).await.unwrap();
    assert_eq!(within(again.next()).await, Some(TurnEvent::Skipped));
    assert_eq!(program.received().len(), 1);
    let taken = agent.send(NewTurn::new("other").id("once")).await;
    let taken = taken.unwrap_err();
    assert!(matches!(taken, SendError::IdTaken));
    assert_eq!(taken.applied(), Applied::Unknown);

    within(agent.close(Close::Now)).await.unwrap();
    for turn in [&turn, &again] {
        assert_eq!(within(turn.result()).await, Ok(ExecutionOutcome::Cancelled));
    }
    assert_eq!(read(&mut again).await, []);
}

#[tokio::test]
async fn spec_embed_009_a_message_sent_again_joins_under_other_limits() {
    let host = Host::new();
    let message = || NewTurn::new("hello").id("once");
    let agent = host.start(stand_in([])).await;
    let turn = agent.send(message()).await.unwrap();
    within(turn.result()).await.unwrap();
    within(agent.close(Close::Now)).await.unwrap();
    drop((agent, turn));
    let limits = TokenLimits::new(500, 50).unwrap();
    let smaller = Arc::new(StandInAgent::new(capabilities_within(limits)));
    let agent = Agent::open(host.parts(smaller.clone()).await)
        .await
        .unwrap();
    within(agent.start()).await.unwrap();
    let again = agent.send(message()).await.unwrap();
    assert_eq!(
        within(again.result()).await,
        Ok(ExecutionOutcome::Completed)
    );
    assert!(smaller.received().is_empty());
}

#[tokio::test]
async fn spec_embed_009_a_message_that_went_on_under_another_id_says_skipped() {
    let host = Host::new();
    let agent = host.start(stand_in([Conduct::Stalls])).await;
    let mut turn = agent.send(NewTurn::new("hello").id("cut")).await.unwrap();
    working(&mut turn).await;
    within(agent.close(Close::ForRestart)).await.unwrap();
    drop((agent, turn));
    host.resume_owed().await;
    let agent = host.start(stand_in([])).await;
    let mut again = agent.send(NewTurn::new("hello").id("cut")).await.unwrap();
    assert_eq!(read(&mut again).await, [TurnEvent::Skipped]);
    assert_eq!(
        within(again.result()).await,
        Ok(ExecutionOutcome::Completed)
    );
}

#[tokio::test]
async fn spec_embed_009_a_dropped_turn_goes_on() {
    let agent = Host::new().start(stand_in([])).await;
    let message = || NewTurn::new("hello").id("kept");
    drop(agent.send(message()).await.unwrap());
    let turn = agent.send(message()).await.unwrap();
    assert_eq!(within(turn.result()).await, Ok(ExecutionOutcome::Completed));
}

#[tokio::test]
async fn spec_embed_021_messages_wait_for_a_start_and_starts_join() {
    let program = Arc::new(stand_in([]));
    let host = Host::new();
    let agent = Agent::open(host.parts(program.clone()).await)
        .await
        .unwrap();
    let mut turn = agent.send("early").await.unwrap();
    assert!(program.received().is_empty());
    let (one, other) = within(async { tokio::join!(agent.start(), agent.start()) }).await;
    one.unwrap();
    other.unwrap();
    within(agent.start()).await.unwrap();
    assert_eq!(program.opened().len(), 1);
    assert_eq!(read(&mut turn).await, [text("early")]);
    assert_eq!(agent.session_id(), "conversation");
}

#[tokio::test]
async fn spec_embed_021_a_failed_start_is_told_and_a_new_agent_tries_again() {
    let host = Host::new();
    let agent = host.open(Broken::new(None)).await;
    let signed_out = StartFault::Provider(ProviderFault::SignIn { said: None });
    for _ in 0..2 {
        let error = within(agent.start()).await.unwrap_err();
        assert!(matches!(&error, StartError::Failed { .. }), "{error:?}");
        assert_eq!(error.why(), &signed_out);
        assert_eq!(error.applied(), Applied::No);
        assert!(error.left().is_none() && error.also().is_empty());
    }
    let refused = agent.send("hello").await.unwrap_err();
    assert!(
        matches!(&refused, SendError::NotReady(why) if *why == signed_out),
        "{refused:?}"
    );
    within(agent.close(Close::Now)).await.unwrap();
    drop(agent);
    let agent = host.start(stand_in([])).await;
    let turn = agent.send("hello").await.unwrap();
    assert_eq!(within(turn.result()).await, Ok(ExecutionOutcome::Completed));
}

#[tokio::test]
async fn spec_embed_021_a_start_that_leaves_a_program_gives_the_agent_back() {
    let ended = Arc::new(AtomicBool::new(false));
    let agent = Host::new().open(Broken::new(Some(ended.clone()))).await;
    let error = within(agent.start()).await.unwrap_err();
    assert_eq!(error.applied(), Applied::Unknown);
    assert!(!error.also().is_empty(), "{error:?}");
    let agent = error.left().unwrap();
    let kept = within(agent.close(Close::Now)).await.unwrap_err();
    assert!(
        matches!(&kept, CloseError::Kept { left: Leftover::Program, report } if !report.released()),
        "{kept:?}"
    );
    ended.store(true, Ordering::SeqCst);
    let report = within(agent.close(Close::Now)).await.unwrap();
    assert!(report.released() && report.forced(), "{report:?}");
}

#[tokio::test]
async fn spec_embed_021_a_session_has_one_agent() {
    let host = Host::new();
    let first = host.start(stand_in([])).await;
    let second = host.try_open(Arc::new(stand_in([]))).await;
    let error = second.unwrap_err();
    assert_eq!(error.why(), &StartFault::Store(StorageError::Busy));
    within(first.close(Close::Now)).await.unwrap();
    drop(first);
    host.start(stand_in([])).await;
}

#[tokio::test]
async fn spec_embed_010_a_closed_agent_stays_closed() {
    let program = Arc::new(stand_in([Conduct::Stalls]));
    let host = Host::new();
    let agent = Agent::open(host.parts(program.clone()).await)
        .await
        .unwrap();
    within(agent.start()).await.unwrap();
    let mut turn = agent.send("hello").await.unwrap();
    working(&mut turn).await;
    let waiting = agent.send("behind").await.unwrap();
    let report = within(agent.close(Close::Now)).await.unwrap();
    assert!(report.released() && !report.forced());
    assert!(report.also().is_empty(), "{report:?}");
    assert_eq!(within(turn.result()).await, Ok(ExecutionOutcome::Cancelled));
    let unsent = within(waiting.result()).await.unwrap_err();
    assert_eq!(unsent.why(), &TurnFault::Closed);
    assert_eq!((unsent.applied(), unsent.owed()), (Applied::No, false));

    let refused = agent.send("late").await.unwrap_err();
    assert!(matches!(refused, SendError::Closed), "{refused:?}");
    assert_eq!(refused.applied(), Applied::No);
    assert_eq!(agent.reviews().list(), Ok(Vec::new()));
    assert_eq!(within(agent.close(Close::WhenIdle)).await, Ok(report));
    assert_eq!(program.opened().len(), 1);

    let unstarted = Host::new().open(stand_in([])).await;
    within(unstarted.close(Close::Now)).await.unwrap();
    let error = within(unstarted.start()).await.unwrap_err();
    assert_eq!(error.why(), &StartFault::Closed);
}

#[tokio::test]
async fn spec_embed_010_a_start_after_a_close_says_closed() {
    let agent = Host::new().start(stand_in([])).await;
    within(agent.close(Close::Now)).await.unwrap();
    let error = within(agent.start()).await.unwrap_err();
    assert!(matches!(&error, StartError::Failed { .. }), "{error:?}");
    assert_eq!(error.why(), &StartFault::Closed);
}

#[tokio::test]
async fn spec_embed_005_a_message_sent_during_a_recovery_is_told_to_wait() {
    let program = Arc::new(Asking::new());
    let agent = Agent::open(Host::new().parts(program.clone()).await)
        .await
        .unwrap();
    within(agent.start()).await.unwrap();
    program.release(Release::Waits);
    let broken = agent.send("break").await.unwrap();
    within(program.releasing()).await;
    let refused = agent.send("hello").await.unwrap_err();
    assert!(matches!(refused, SendError::Recovering), "{refused:?}");
    assert_eq!(refused.applied(), Applied::No);
    program.release(Release::Works);
    let error = within(broken.result()).await.unwrap_err();
    assert_eq!(
        error.why(),
        &TurnFault::Provider(ProviderFault::Lost("pipe".into()))
    );
    let mut next = within(async {
        loop {
            match agent.send("permission").await {
                Ok(turn) => return turn,
                Err(SendError::Recovering) => tokio::task::yield_now().await,
                Err(other) => panic!("{other:?}"),
            }
        }
    })
    .await;
    let review = permission(&mut next).await;
    within(agent.reviews().deny(&review)).await.unwrap();
    assert_eq!(within(next.result()).await, Ok(ExecutionOutcome::Completed));
}

#[tokio::test]
async fn spec_embed_005_an_agent_that_cannot_recover_asks_for_a_close() {
    let program = Arc::new(Asking::new());
    let agent = Agent::open(Host::new().parts(program.clone()).await)
        .await
        .unwrap();
    within(agent.start()).await.unwrap();
    program.release(Release::Fails);
    let broken = agent.send("break").await.unwrap();
    within(broken.result()).await.unwrap_err();
    let refused = within(async {
        loop {
            match agent.send("hello").await.unwrap_err() {
                SendError::Recovering => tokio::task::yield_now().await,
                other => return other,
            }
        }
    })
    .await;
    assert!(matches!(refused, SendError::NeedsClose), "{refused:?}");
    let error = within(agent.start()).await.unwrap_err();
    assert!(matches!(error, StartError::Left { .. }), "{error:?}");
    program.release(Release::Works);
    assert!(within(agent.close(Close::Now)).await.unwrap().released());
}

#[tokio::test]
async fn spec_embed_006_a_turn_whose_end_was_not_saved_is_owed() {
    let host = Host::new();
    let agent = host.start(stand_in([Conduct::Stalls])).await;
    let mut turn = agent.send("hello").await.unwrap();
    working(&mut turn).await;
    let waiting = agent.send("behind").await.unwrap();
    host.storage.refusing.store(true, Ordering::SeqCst);
    let failed = within(agent.close(Close::Now)).await.unwrap_err();
    assert_eq!(failed.applied(), Applied::Unknown);
    let error = within(waiting.result()).await.unwrap_err();
    assert_eq!((error.applied(), error.owed()), (Applied::Unknown, true));
}

#[tokio::test]
async fn spec_embed_006_a_turn_answers_the_same_without_its_agent() {
    let agent = Host::new().start(stand_in([Conduct::Stalls])).await;
    let mut turn = agent.send("hello").await.unwrap();
    working(&mut turn).await;
    let waiting = agent.send("behind").await.unwrap();
    within(agent.close(Close::Now)).await.unwrap();
    drop(agent);
    let error = within(waiting.result()).await.unwrap_err();
    assert_eq!((error.applied(), error.owed()), (Applied::No, false));
}

#[tokio::test]
async fn spec_embed_006_a_turn_owed_after_a_restart_says_so() {
    let host = Host::new();
    let agent = host.start(stand_in([Conduct::Stalls])).await;
    let mut turn = agent.send("hello").await.unwrap();
    working(&mut turn).await;
    let waiting = agent.send("behind").await.unwrap();
    within(agent.close(Close::ForRestart)).await.unwrap();
    for turn in [turn, waiting] {
        let error = within(turn.result()).await.unwrap_err();
        assert_eq!(error.why(), &TurnFault::Closed);
        assert_eq!((error.applied(), error.owed()), (Applied::Unknown, true));
    }
}

#[tokio::test]
async fn spec_embed_005_a_broken_turn_says_what_broke() {
    for (conduct, said) in [
        (Conduct::Dies, vec![]),
        (Conduct::Malformed, vec![]),
        (Conduct::LosesAnswer, vec![text(WORKING)]),
    ] {
        let agent = Host::new().start(stand_in([conduct])).await;
        let mut turn = agent.send("hello").await.unwrap();
        let error: TurnError = within(turn.result()).await.unwrap_err();
        let malformed = conduct == Conduct::Malformed;
        assert!(
            match error.why() {
                TurnFault::Provider(ProviderFault::BrokeProtocol(_)) => malformed,
                TurnFault::Provider(ProviderFault::Lost(_)) => !malformed,
                _ => false,
            },
            "{error:?}"
        );
        assert_eq!(error.applied(), Applied::Unknown);
        assert_eq!(read(&mut turn).await, said);
        let next = agent.send("again").await.unwrap();
        assert_eq!(within(next.result()).await, Ok(ExecutionOutcome::Completed));
    }
}

#[tokio::test]
async fn spec_embed_006_what_cannot_be_sent_is_refused_unsent() {
    let program = Arc::new(stand_in([]));
    let host = Host::new();
    let agent = Agent::open(host.parts(program.clone()).await)
        .await
        .unwrap();
    within(agent.start()).await.unwrap();
    for message in [NewTurn::new(""), NewTurn::new("hello").id("")] {
        let refused = agent.send(message).await.unwrap_err();
        assert!(
            matches!(&refused, SendError::Refused(InputRefusal::Invalid(_))),
            "{refused:?}"
        );
        assert_eq!(refused.applied(), Applied::No);
    }
    assert!(program.received().is_empty());
}

#[tokio::test]
async fn spec_embed_006_an_unsaved_message_is_not_sent() {
    let program = Arc::new(stand_in([]));
    let host = Host::new();
    let agent = Agent::open(host.parts(program.clone()).await)
        .await
        .unwrap();
    within(agent.start()).await.unwrap();
    host.storage.refusing.store(true, Ordering::SeqCst);
    let error = within(agent.send("hello")).await.unwrap_err();
    let SendError::NotSaved { why, applied } = &error else {
        panic!("{error:?}");
    };
    assert_eq!(why, &StorageError::Io("disk full".into()));
    assert_eq!(*applied, Applied::No);
    assert!(program.received().is_empty());
}

#[tokio::test]
async fn spec_embed_006_a_save_that_may_have_landed_is_unknown() {
    let host = Host::new();
    let agent = host.start(stand_in([])).await;
    host.storage.misreporting.store(true, Ordering::SeqCst);
    let error = within(agent.send("hello")).await.unwrap_err();
    assert!(matches!(&error, SendError::NotSaved { .. }), "{error:?}");
    assert_eq!(error.applied(), Applied::Unknown);
}

#[tokio::test]
async fn spec_embed_005_a_missing_record_is_named() {
    let host = Host::new();
    let agent = host.start(stand_in([])).await;
    host.audit.refusing.store(true, Ordering::SeqCst);
    let error = within(agent.send("hello")).await.unwrap_err();
    assert_eq!(error.applied(), Applied::Unknown);
    let SendError::Unrecorded { turn, missing } = error else {
        panic!("{error:?}");
    };
    assert_eq!(missing, EvidenceFault::Audit);
    let _ended = within(turn.result()).await;
    let _closed = within(agent.close(Close::Now)).await;
}

async fn permission(turn: &mut Turn) -> Permission {
    match within(turn.next()).await {
        Some(TurnEvent::Review(Review::Permission(permission))) => permission,
        other => panic!("{other:?}"),
    }
}

async fn question(turn: &mut Turn) -> Question {
    match within(turn.next()).await {
        Some(TurnEvent::Review(Review::Question(question))) => question,
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn spec_embed_022_a_permission_is_answered_once() {
    let agent = Host::new().start(Asking::new()).await;
    for (allow, listed) in [(true, false), (false, true)] {
        let mut turn = agent.send("permission").await.unwrap();
        let mut review = permission(&mut turn).await;
        assert_eq!((review.title(), review.tool()), ("Write", "Write"));
        assert_eq!(review.arguments_json(), "{\"path\":\"a\"}");
        assert_eq!((review.turn_id(), review.options().len()), (turn.id(), 2));
        let waiting = agent.reviews().list().unwrap();
        let [Review::Permission(found)] = waiting.as_slice() else {
            panic!("{waiting:?}");
        };
        assert_eq!(found.id(), review.id());
        assert!(review.id().to_string().starts_with("permission:"));
        assert!(review.id().to_string().ends_with(":review"));
        if listed {
            review = found.clone();
        }
        let reviews = agent.reviews();
        within(async {
            if allow {
                reviews.allow_once(&review).await
            } else {
                reviews.deny(&review).await
            }
        })
        .await
        .unwrap();
        let said = if allow { "yes" } else { "no" };
        assert_eq!(read(&mut turn).await, [text(said)]);
        let late = within(reviews.deny(&review)).await.unwrap_err();
        assert_eq!(late, ReviewError::NotWaiting);
        assert_eq!(late.applied(), Applied::No);
        assert_eq!(reviews.list(), Ok(Vec::new()));
    }
}

#[tokio::test]
async fn spec_embed_022_an_answer_that_is_not_offered_leaves_the_review() {
    let agent = Host::new().start(Asking::new()).await;
    let mut turn = agent.send("only-deny").await.unwrap();
    let review = permission(&mut turn).await;
    let refused = within(agent.reviews().allow_once(&review)).await;
    assert!(matches!(refused, Err(ReviewError::Invalid(_))));
    assert_eq!(agent.reviews().list().unwrap().len(), 1);
    within(agent.reviews().deny(&review)).await.unwrap();
    assert_eq!(within(turn.result()).await, Ok(ExecutionOutcome::Completed));
}

#[tokio::test]
async fn spec_embed_022_an_option_of_another_review_is_refused() {
    let agent = Host::new().start(Asking::new()).await;
    let mut turn = agent.send("permission").await.unwrap();
    let review = permission(&mut turn).await;
    let reviews = agent.reviews();
    let other = PermissionOptionId::new("other").unwrap();
    let refused = within(reviews.choose(&review, &other)).await;
    assert!(matches!(refused, Err(ReviewError::Invalid(_))));
    assert_eq!(reviews.list().unwrap().len(), 1);
    let offered = review.options()[1].id();
    within(reviews.choose(&review, offered)).await.unwrap();
    assert_eq!(read(&mut turn).await, [text("yes")]);
}

#[tokio::test]
async fn spec_embed_022_once_never_picks_an_answer_that_lasts() {
    let agent = Host::new().start(Asking::new()).await;
    for (allow, said) in [(true, "yes"), (false, "no")] {
        let mut turn = agent.send("longer-first").await.unwrap();
        let review = permission(&mut turn).await;
        assert_eq!(review.options().len(), 6);
        let reviews = agent.reviews();
        within(async {
            if allow {
                reviews.allow_once(&review).await
            } else {
                reviews.deny(&review).await
            }
        })
        .await
        .unwrap();
        assert_eq!(read(&mut turn).await, [text(said)]);
    }
}

#[tokio::test]
async fn spec_embed_022_a_question_is_answered_or_declined() {
    let agent = Host::new().start(Asking::new()).await;
    let choose =
        |color: &str| vec![QuestionChoice::new("color", vec![color.into()], None).unwrap()];
    for answered in [true, false] {
        let mut turn = agent.send("question").await.unwrap();
        let asked = question(&mut turn).await;
        assert_eq!(asked.asks(), &fixtures::asked());
        assert_eq!(asked.turn_id(), turn.id());
        let waiting = agent.reviews().list().unwrap();
        let [Review::Question(found)] = waiting.as_slice() else {
            panic!("{waiting:?}");
        };
        assert_eq!(found.id(), asked.id());
        assert!(asked.id().to_string().starts_with("question:"));
        assert!(asked.id().to_string().ends_with(":ask"));
        let reviews = agent.reviews();
        let refused = within(reviews.answer(&asked, choose("red"))).await;
        assert!(
            matches!(refused, Err(ReviewError::Invalid(_))),
            "{refused:?}"
        );
        let said = if answered {
            within(reviews.answer(found, choose("green")))
                .await
                .unwrap();
            "green"
        } else {
            within(reviews.decline(&asked)).await.unwrap();
            "declined"
        };
        assert_eq!(read(&mut turn).await, [text(said)]);
        let late = within(reviews.decline(&asked)).await;
        assert_eq!(late, Err(ReviewError::NotWaiting));
    }
}

#[tokio::test]
async fn spec_embed_022_a_close_ends_the_wait() {
    let agent = Host::new().start(Asking::new()).await;
    let mut turn = agent.send("permission").await.unwrap();
    let review = permission(&mut turn).await;
    within(agent.close(Close::Now)).await.unwrap();
    let late = within(agent.reviews().allow_once(&review)).await;
    assert_eq!(late, Err(ReviewError::NotWaiting));
    assert_eq!(within(turn.result()).await, Ok(ExecutionOutcome::Cancelled));
}

#[tokio::test]
async fn spec_embed_022_a_closed_agent_takes_no_answer_to_a_question() {
    let agent = Host::new().start(Asking::new()).await;
    let mut turn = agent.send("question").await.unwrap();
    let asked = question(&mut turn).await;
    within(agent.close(Close::Now)).await.unwrap();
    let late = within(agent.reviews().decline(&asked)).await;
    assert_eq!(late, Err(ReviewError::NotWaiting));
}

#[tokio::test]
async fn spec_embed_005_a_turn_behind_a_failed_one_was_not_closed() {
    let agent = Host::new().start(Asking::new()).await;
    let mut first = agent.send("permission").await.unwrap();
    let review = permission(&mut first).await;
    let broken = agent.send("break").await.unwrap();
    let behind = agent.send("permission").await.unwrap();
    within(agent.reviews().deny(&review)).await.unwrap();
    within(broken.result()).await.unwrap_err();
    let error = within(behind.result()).await.unwrap_err();
    assert_eq!(error.why(), &TurnFault::Stopped);
    assert_eq!((error.applied(), error.owed()), (Applied::Unknown, true));
}

#[tokio::test]
async fn spec_embed_009_a_turn_says_that_an_unsaved_event_is_missing() {
    let host = Host::new();
    let agent = host.start(Asking::new()).await;
    let mut turn = agent.send("permission").await.unwrap();
    let review = permission(&mut turn).await;
    host.storage.refusing.store(true, Ordering::SeqCst);
    let _answered = within(agent.reviews().allow_once(&review)).await;
    assert_eq!(read(&mut turn).await.last(), Some(&TurnEvent::Skipped));
    within(turn.result()).await.unwrap_err();
}

/// On several threads, a task of the agent may still end when its caller goes on.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_embed_021_a_released_session_opens_again_at_once() {
    let host = Host::new();
    for round in 0..100 {
        let agent = host.open(Broken::new(None)).await;
        within(agent.start()).await.unwrap_err();
        drop(agent);
        let agent = host.start(stand_in([])).await;
        let turn = agent.send(format!("hello {round}")).await.unwrap();
        within(turn.result()).await.unwrap();
        assert!(within(agent.close(Close::Now)).await.unwrap().released());
    }
}

#[tokio::test]
async fn spec_embed_005_a_message_whose_record_was_refused_was_stopped_and_not_closed() {
    let host = Host::new();
    let agent = host.start(stand_in([])).await;
    host.audit.refusing.store(true, Ordering::SeqCst);
    let error = within(agent.send("hello")).await.unwrap_err();
    let SendError::Unrecorded { turn, .. } = error else {
        panic!("{error:?}");
    };
    let error = within(turn.result()).await.unwrap_err();
    assert_eq!(error.why(), &TurnFault::Stopped);
}

#[tokio::test]
async fn spec_embed_021_a_failed_start_does_not_wait_for_a_waiting_close() {
    let host = Host::new();
    let program = NeverOpens::new();
    let opening = program.opening.clone();
    let agent = host.open(program).await;
    let starting = agent.clone();
    let starting = tokio::spawn(async move { starting.start().await.map_err(drop) });
    within(opening.notified()).await;
    host.audit.refuse_once.store(true, Ordering::SeqCst);
    let unrecorded = within(agent.send("hello")).await.unwrap_err();
    assert!(matches!(unrecorded, SendError::Unrecorded { .. }));
    within(starting).await.unwrap().unwrap_err();
    let _waiting = within(agent.send("behind")).await.unwrap();
    let closer = agent.clone();
    let closing = tokio::spawn(async move { closer.close(Close::WhenIdle).await });
    let refused = within(async {
        loop {
            match agent.send("late").await {
                Ok(_) => tokio::task::yield_now().await,
                Err(error) => return error,
            }
        }
    })
    .await;
    assert!(matches!(refused, SendError::Closed), "{refused:?}");
    within(agent.start()).await.unwrap_err();
    assert!(within(agent.close(Close::Now)).await.unwrap().released());
    within(closing).await.unwrap().unwrap();
}
