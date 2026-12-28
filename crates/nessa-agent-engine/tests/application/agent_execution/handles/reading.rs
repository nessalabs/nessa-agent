//! What an agent says of itself, at every step.
use super::{
    fixtures::{Asking, Broken, NeverOpens, Release},
    permission, stand_in, within, Host,
};
use nessa_agent_engine::handles::{
    Agent, Close, EvidenceFault, Phase, ProviderFault, Stage, StartFault, State,
};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

fn stages(state: &State) -> Vec<(&str, Stage)> {
    let unfinished = state.unfinished().iter();
    unfinished
        .map(|message| (message.id(), message.stage()))
        .collect()
}

fn now(agent: &Agent) -> (Phase, bool) {
    let state = agent.state();
    (state.phase(), state.may_hold_program())
}

/// Ends what reads beside a test, also when the test fails.
struct Ending(Arc<AtomicBool>);
impl Drop for Ending {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

async fn until(agent: &Agent, phase: Phase) {
    within(async {
        while agent.state().phase() != phase {
            tokio::task::yield_now().await;
        }
    })
    .await;
}

#[tokio::test]
async fn spec_embed_030_a_start_and_a_close_are_told_apart() {
    let program = NeverOpens::new();
    let opening = program.opening.clone();
    let agent = Host::new().open(program).await;
    assert_eq!(now(&agent), (Phase::NotStarted, false));
    let turn = agent.send("hello").await.unwrap();
    assert_eq!(stages(&agent.state()), [(turn.id(), Stage::Waits)]);
    let starting = {
        let agent = agent.clone();
        tokio::spawn(async move { agent.start().await.is_ok() })
    };
    within(opening.notified()).await;
    assert_eq!(now(&agent), (Phase::Starting, true));
    assert!(agent.state().program_group().is_none());
    within(agent.close(Close::Now)).await.unwrap();
    assert!(!within(starting).await.unwrap());
    assert_eq!(now(&agent), (Phase::Closed, false));
    assert_eq!(agent.state().unfinished(), []);
}

#[tokio::test]
async fn spec_embed_030_each_step_of_a_turn_is_told() {
    let host = Host::new();
    let program = Asking::new();
    let agent = host.start(program.clone()).await;
    assert_eq!(now(&agent), (Phase::Ready, true));
    assert_eq!(*agent.state().program_group().unwrap().borrow(), 7);
    program.ready(Release::Waits);
    let mut turn = agent.send("permission").await.unwrap();
    let behind = agent.send("only-deny").await.unwrap();
    within(program.preparing()).await;
    let waits = (behind.id(), Stage::Waits);
    let id = turn.id().to_owned();
    assert_eq!(stages(&agent.state()), [(&*id, Stage::Starts), waits]);
    program.ready(Release::Works);
    let review = permission(&mut turn).await;
    assert_eq!(stages(&agent.state()), [(&*id, Stage::Runs), waits]);
    let reading = agent.state();
    assert_eq!(reading.running(), Some(reading.unfinished()[0].run()));
    assert_eq!(reading.running().unwrap().as_str(), turn.run());
    host.storage.holding.send_replace(Some("Completed"));
    within(agent.reviews().deny(&review)).await.unwrap();
    within(host.storage.held()).await;
    assert_eq!(stages(&agent.state()), [(&*id, Stage::Ends), waits]);
    host.storage.holding.send_replace(None);
    assert!(within(turn.result()).await.is_ok());
    assert!(stages(&agent.state()).iter().all(|(other, _)| *other != id));
    program.release(Release::Waits);
    let closing = {
        let agent = agent.clone();
        tokio::spawn(async move { agent.close(Close::Now).await.is_ok() })
    };
    within(program.releasing()).await;
    assert_eq!(now(&agent), (Phase::Closing, true));
    program.release(Release::Works);
    assert!(within(closing).await.unwrap());
    assert_eq!(now(&agent), (Phase::Closed, false));
    assert!(within(behind.result()).await.is_ok());
    assert_eq!(agent.state().unfinished(), []);
}

#[tokio::test]
async fn spec_embed_030_a_close_that_waits_is_a_close() {
    let agent = Host::new().start(Asking::new()).await;
    let mut turn = agent.send("permission").await.unwrap();
    let review = permission(&mut turn).await;
    let closing = {
        let agent = agent.clone();
        tokio::spawn(async move { agent.close(Close::WhenIdle).await.is_ok() })
    };
    until(&agent, Phase::Closing).await;
    assert_eq!(stages(&agent.state()), [(turn.id(), Stage::Runs)]);
    within(agent.reviews().deny(&review)).await.unwrap();
    assert!(within(closing).await.unwrap());
    assert_eq!(now(&agent), (Phase::Closed, false));
}

#[tokio::test]
async fn spec_embed_030_a_failure_says_what_is_left() {
    let program = Asking::new();
    let agent = Host::new().start(program.clone()).await;
    program.release(Release::Waits);
    let broken = agent.send("break").await.unwrap();
    within(program.releasing()).await;
    assert_eq!(now(&agent), (Phase::Recovering, true));
    program.release(Release::Fails);
    within(broken.result()).await.unwrap_err();
    until(&agent, Phase::NeedsClose).await;
    assert_eq!(now(&agent), (Phase::NeedsClose, true));
    within(agent.close(Close::Now)).await.unwrap_err();
    assert_eq!(now(&agent), (Phase::Closed, true));
    program.release(Release::Works);
    within(agent.close(Close::Now)).await.unwrap();
    assert_eq!(now(&agent), (Phase::Closed, false));

    let ended = Arc::new(AtomicBool::new(false));
    let agent = Host::new().open(Broken::new(Some(ended.clone()))).await;
    within(agent.start()).await.unwrap_err();
    assert_eq!(now(&agent), (Phase::NeedsClose, true));
    ended.store(true, Ordering::SeqCst);
    within(agent.close(Close::Now)).await.unwrap();
    assert_eq!(now(&agent), (Phase::Closed, false));
}

#[tokio::test]
async fn spec_embed_030_a_start_that_failed_says_why() {
    let agent = Host::new().open(Broken::new(None)).await;
    let told = |agent: &Agent| {
        let state = agent.state();
        (state.start_fault().cloned(), state.unrecorded())
    };
    assert_eq!(told(&agent), (None, None));
    within(agent.start()).await.unwrap_err();
    let signed_out = StartFault::Provider(ProviderFault::SignIn { said: None });
    assert_eq!(told(&agent), (Some(signed_out), None));

    let host = Host::new();
    host.audit.refusing_named("ContextPublished");
    let agent = host.open(stand_in([])).await;
    let failed = within(agent.start()).await.unwrap_err();
    let unrecorded = StartFault::Unrecorded(EvidenceFault::Audit);
    assert_eq!(failed.why(), &unrecorded);
    assert_eq!(told(&agent), (Some(unrecorded), Some(EvidenceFault::Audit)));
    assert_eq!(now(&agent), (Phase::NeedsClose, false));

    let agent = Host::new().start(stand_in([])).await;
    assert_eq!(told(&agent), (None, None));
    within(agent.close(Close::Now)).await.unwrap();
    assert_eq!(told(&agent), (None, None));
}

#[tokio::test]
async fn spec_embed_030_a_host_reads_the_session_an_agent_works_on() {
    let agent = Host::new().start(stand_in([])).await;
    let turn = agent.send("hello").await.unwrap();
    within(turn.result()).await.unwrap();
    let saved = agent.session().snapshot().await.unwrap();
    let ids = saved.invocations.iter();
    let ids: Vec<_> = ids
        .map(|saved| saved.request.execution_id.as_str())
        .collect();
    assert_eq!(ids, [turn.run()]);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_embed_030_a_message_is_in_the_reading_until_its_result_is_there() {
    let agent = Host::new().start(stand_in([])).await;
    let done = Arc::new(AtomicBool::new(false));
    let reader = {
        let (agent, done) = (agent.clone(), done.clone());
        tokio::task::spawn_blocking(move || {
            let mut seen = Vec::new();
            while !done.load(Ordering::SeqCst) {
                let state = agent.state();
                assert_eq!(
                    (state.phase(), state.may_hold_program()),
                    (Phase::Ready, true)
                );
                let has_it = |stage| matches!(stage, Stage::Starts | Stage::Runs);
                let staged = stages(&state);
                assert!(staged.iter().filter(|(_, stage)| has_it(*stage)).count() <= 1);
                seen.extend(staged.into_iter().map(|(_, stage)| stage));
            }
            seen
        })
    };
    let ending = Ending(done);
    for _ in 0..200 {
        let turn = agent.send("hello").await.unwrap();
        let id = turn.id().to_owned();
        assert!(within(turn.result()).await.is_ok());
        assert_eq!(stages(&agent.state()), [], "{id} has ended");
    }
    drop(ending);
    assert!(!within(reader).await.unwrap().is_empty());
}

#[tokio::test]
async fn spec_embed_030_what_an_agent_is_and_can_do() {
    let agent = Host::new().open(Asking::new()).await;
    let about = agent.about();
    assert_eq!(about.agent().model_id(), "small");
    assert_eq!(about.model_limits().limits().max_output(), 100);
    assert!(about.offered() && !about.operations().negotiated());
    within(agent.start()).await.unwrap();
    assert!(agent.about().operations().negotiated());
}
