//! What an agent does when nobody holds it any more.
use super::{
    fixtures::{Asking, NeverOpens, Release},
    permission, question, read, stand_in, text, within, working, Host,
};
use nessa_agent_engine::{
    agent_execution::{
        providers::{stand_in::Conduct, AgentProvider},
        sessions::StorageError,
    },
    handles::{Actor, Agent, Applied, Phase, StartFault},
};
use std::{
    future::{poll_fn, Future},
    sync::{atomic::Ordering, Arc},
    task::Poll,
    time::Duration,
};

/// Open the session as soon as it is free.
async fn open_again(host: &Host, program: impl AgentProvider + 'static) -> Agent {
    let program: Arc<dyn AgentProvider> = Arc::new(program);
    within(async {
        loop {
            match host.try_open(program.clone()).await {
                Ok(agent) => return agent,
                Err(error) => {
                    assert_eq!(error.why(), &StartFault::Store(StorageError::Busy));
                    tokio::task::yield_now().await;
                }
            }
        }
    })
    .await
}

#[tokio::test]
async fn spec_embed_008_a_dropped_agent_ends_what_it_took_and_closes() {
    let host = Host::new();
    let program = Asking::new();
    let agent = host.start(program.clone()).await;
    let mut first = agent.send("permission").await.unwrap();
    permission(&mut first).await;
    let mut second = agent.send("question").await.unwrap();
    let mut third = agent.send("only-allow").await.unwrap();
    drop(agent);
    assert_eq!(read(&mut first).await.last(), Some(&text("no")));
    question(&mut second).await;
    assert_eq!(read(&mut second).await, [text("declined")]);
    permission(&mut third).await;
    assert_eq!(read(&mut third).await, [text("withdrawn")]);
    within(program.releasing()).await;
    let sent = program.sent();
    let [denied, declined, withdrawn] = sent.as_slice() else {
        panic!("{sent:#?}");
    };
    assert!(denied.contains("nobody-can-answer"), "{denied}");
    assert!(declined.contains("choices: None"), "{declined}");
    assert!(withdrawn.contains("nobody_left"), "{withdrawn}");
    assert!(
        sent.iter().all(|asked| asked.contains("owner")),
        "{sent:#?}"
    );
    open_again(&host, Asking::new()).await;
}

#[tokio::test]
async fn spec_embed_008_a_review_that_comes_after_the_drop_is_declined() {
    let host = Host::new();
    let program = Asking::new();
    let agent = host.start(program.clone()).await;
    program.ready(Release::Waits);
    let mut turn = agent.send("permission").await.unwrap();
    within(program.preparing()).await;
    drop(agent);
    program.ready(Release::Works);
    permission(&mut turn).await;
    assert_eq!(read(&mut turn).await, [text("no")]);
    open_again(&host, Asking::new()).await;
}

#[tokio::test]
async fn spec_embed_008_a_review_is_declined_only_once_it_is_kept() {
    let host = Host::new();
    let program = Asking::new();
    let agent = host.start(program.clone()).await;
    program.hold_events();
    let mut first = agent.send("permission").await.unwrap();
    let mut second = agent.send("permission").await.unwrap();
    within(program.asked()).await;
    drop(agent);
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(program.sent().is_empty());
    program.let_events_go();
    for turn in [&mut first, &mut second] {
        permission(turn).await;
        assert_eq!(read(turn).await, [text("no")]);
    }
    open_again(&host, Asking::new()).await;
}

#[tokio::test]
async fn spec_embed_008_an_agent_that_is_dropped_idle_is_closed() {
    let host = Host::new();
    let program = Asking::new();
    let agent = host.start(program.clone()).await;
    drop(agent);
    within(program.releasing()).await;
    open_again(&host, Asking::new()).await;

    let host = Host::new();
    drop(host.open(stand_in([])).await);
    open_again(&host, stand_in([])).await;
}

#[tokio::test]
async fn spec_embed_008_a_message_to_an_agent_that_is_dropped_unstarted_stays_owed() {
    let host = Host::new();
    let program = Arc::new(stand_in([]));
    let agent = Agent::open(host.parts(program.clone()).await)
        .await
        .unwrap();
    let turn = agent.send("hello").await.unwrap();
    drop(agent);
    let error = within(turn.result()).await.unwrap_err();
    assert_eq!((error.applied(), error.owed()), (Applied::Unknown, true));
    drop(open_again(&host, stand_in([])).await);
    assert!(program.received().is_empty());
    host.resume_owed().await;
}

#[tokio::test]
async fn spec_embed_008_a_start_nobody_waits_for_ends() {
    let host = Host::new();
    let program = NeverOpens::new();
    let opening = program.opening.clone();
    let agent = host.open(program).await;
    let starting = tokio::spawn(async move { agent.start().await });
    within(opening.notified()).await;
    starting.abort();
    open_again(&host, stand_in([])).await;
}

#[tokio::test]
async fn spec_embed_036_a_start_that_waits_ends_when_nobody_holds_its_agent() {
    for queued in [false, true] {
        let host = Host::new();
        let program = Arc::new(stand_in([]));
        let agent = Agent::open(host.parts(program.clone()).await);
        let agent = agent.await.unwrap();
        let (is_ready, ready) = tokio::sync::oneshot::channel::<()>();
        let starting = agent.start_after(async { drop(ready.await) });
        let turn = match queued {
            true => Some(agent.send("hello").await.unwrap()),
            false => None,
        };
        drop((agent, starting));
        drop(open_again(&host, stand_in([])).await);
        if let Some(turn) = turn {
            assert!(within(turn.result()).await.unwrap_err().owed());
        }
        assert!(is_ready.is_closed());
        assert!(program.opened().is_empty());
    }
}

#[tokio::test]
async fn spec_embed_008_a_program_that_is_not_released_keeps_the_session() {
    let host = Host::new();
    let program = Asking::new();
    let agent = host.start(program.clone()).await;
    program.release(Release::Waits);
    drop(agent);
    within(program.releasing()).await;
    let again = host.try_open(Arc::new(stand_in([]))).await;
    let error = again.unwrap_err();
    assert_eq!(error.why(), &StartFault::Store(StorageError::Busy));
    program.release(Release::Works);
    open_again(&host, Asking::new()).await;
}

#[tokio::test]
async fn spec_embed_008_a_view_holds_the_agent_and_a_turn_does_not() {
    let host = Host::new();
    let agent = host.start(stand_in([Conduct::Answers])).await;
    let views = (agent.reviews(), agent.queue(), agent.settings());
    let theirs = agent.acting_as(Actor::new("guest", "test").unwrap());
    drop(agent);
    let turn = theirs.send("hello").await.unwrap();
    assert!(within(turn.result()).await.is_ok());
    assert_eq!(theirs.state().phase(), Phase::Ready);
    drop(theirs);
    let (reviews, queue, settings) = views;
    drop((reviews, queue));
    let busy = host.try_open(Arc::new(stand_in([]))).await;
    assert!(busy.is_err());
    assert_eq!(settings.model(), "stand-in");
    drop(settings);
    let _still_held = &turn;
    open_again(&host, stand_in([])).await;
}

#[test]
fn spec_embed_008_an_agent_can_be_dropped_outside_its_runtime() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let host = Host::new();
    let program = Asking::new();
    let (agent, mut turn) = runtime.block_on(async {
        let agent = host.start(program.clone()).await;
        let mut turn = agent.send("permission").await.unwrap();
        permission(&mut turn).await;
        (agent, turn)
    });
    drop(agent);
    runtime.block_on(async {
        assert_eq!(read(&mut turn).await, [text("no")]);
        open_again(&host, Asking::new()).await;
    });
}

#[tokio::test]
async fn spec_embed_008_a_close_that_failed_is_tried_again_by_the_drop() {
    let host = Host::new();
    let program = Asking::new();
    let agent = host.start(program.clone()).await;
    program.release(Release::Fails);
    within(agent.close(super::Close::Now)).await.unwrap_err();
    program.release(Release::Works);
    drop(agent);
    open_again(&host, Asking::new()).await;
}

#[tokio::test]
async fn spec_embed_031_an_open_can_be_dropped_at_every_step() {
    for cut in 0.. {
        let host = Host::new();
        let before = host.start(stand_in([Conduct::Stalls])).await;
        let mut turn = before.send("hello").await.unwrap();
        working(&mut turn).await;
        within(before.close(super::Close::Now)).await.unwrap();
        drop(before);
        host.storage.pausing.store(true, Ordering::SeqCst);
        let mut opening = Box::pin(host.try_open(Arc::new(stand_in([]))));
        let mut opened = false;
        for _ in 0..cut {
            opened = poll_fn(|cx| Poll::Ready(opening.as_mut().poll(cx).is_ready())).await;
            if opened {
                break;
            }
            tokio::task::yield_now().await;
        }
        drop(opening);
        let agent = open_again(&host, stand_in([])).await;
        within(agent.start()).await.unwrap();
        let turn = agent.send("again").await.unwrap();
        assert!(within(turn.result()).await.is_ok());
        if opened {
            assert!(cut > 2, "it has steps to cut");
            return;
        }
    }
}

#[tokio::test]
async fn spec_embed_008_an_agent_ends_when_its_review_cannot_be_declined() {
    for fault in ["audit once", "audit", "storage"] {
        println!("{fault}");
        let host = Host::new();
        let program = Asking::new();
        let agent = host.start(program.clone()).await;
        let mut turn = agent.send("permission").await.unwrap();
        permission(&mut turn).await;
        match fault {
            "audit once" => host.audit.refuse_once.store(true, Ordering::SeqCst),
            "audit" => host.audit.refusing.store(true, Ordering::SeqCst),
            _ => host.storage.refusing.store(true, Ordering::SeqCst),
        }
        drop(agent);
        within(program.releasing()).await;
        host.audit.refusing.store(false, Ordering::SeqCst);
        host.storage.refusing.store(false, Ordering::SeqCst);
        open_again(&host, Asking::new()).await;
    }
}
