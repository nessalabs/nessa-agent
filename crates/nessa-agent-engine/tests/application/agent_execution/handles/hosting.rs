//! What a host that serves many people says and reads for itself.
use super::{
    fixtures::{Asking, Stopping},
    permission, read, stand_in, text, within, Host,
};
use nessa_agent_domain::agent_execution::{
    executions::Initiation,
    prompts::{LinkedFile, PromptText, UserMessage},
};
use nessa_agent_engine::agent_execution::permissions::{
    ActionContext, ApprovalBasis, ApprovalModeSnapshot,
};
use nessa_agent_engine::handles::{
    Actor, Agent, Close, HostTurn, InputRefusal, NewTurn, Permission, Phase, Review, ReviewError,
    SendError, StartError, StartFault,
};
use std::sync::Arc;

fn named(id: &str) -> Actor {
    ActionContext::new("guest", "phone", id).unwrap().into()
}

fn opened(agent: &Agent) -> Permission {
    match agent.reviews().opened().unwrap().as_slice() {
        [Review::Permission(asked)] => asked.clone(),
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn spec_embed_035_a_request_keeps_the_id_its_host_gave_it() {
    let host = Host::new();
    let agent = host.start(Asking::new()).await;
    let guest = agent.acting_as(named("request-7"));
    let mut turn = guest
        .send(NewTurn::new("permission").id("m"))
        .await
        .unwrap();
    assert_eq!((turn.id(), turn.run()), ("m", "m"));
    assert_eq!(host.audit.naming(&["QueueAdmitted", "request-7"]), 1);
    let review = permission(&mut turn).await;
    let reviews = agent.acting_as(named("request-8")).reviews();
    let option = review.options()[0].id().clone();
    let full = ApprovalModeSnapshot::new("full", "raise").unwrap();
    within(reviews.choose_by(&review, &option, ApprovalBasis::Mode(full)))
        .await
        .unwrap();
    assert!(within(turn.result()).await.is_ok());
}

#[tokio::test]
async fn spec_embed_035_a_message_that_a_host_built_goes_as_it_is() {
    let program = Arc::new(stand_in([]));
    let agent = Agent::open(Host::new().parts(program.clone()).await)
        .await
        .unwrap();
    within(agent.start()).await.unwrap();
    let words = PromptText::new("look".to_owned()).unwrap();
    let file = LinkedFile::new("/tmp/seen".to_owned()).unwrap();
    let built = UserMessage::new(Some(words), Vec::new(), vec![file], Vec::new()).unwrap();
    let turn = agent.send(NewTurn::built(built.clone())).await.unwrap();
    assert!(within(turn.result()).await.is_ok());
    assert_eq!(program.received()[0].user_message, built);

    let mut most = HostTurn::new(Initiation::owner());
    most.answer_tokens = Some(u32::MAX);
    let refused = agent.send(NewTurn::new("x").host(most)).await.unwrap_err();
    assert!(
        matches!(refused, SendError::Refused(InputRefusal::Invalid(_))),
        "{refused:?}"
    );
}

#[tokio::test]
async fn spec_embed_035_a_host_sees_a_review_before_people_are_told() {
    let program = Asking::new();
    let agent = Host::new().start(program.clone()).await;
    program.hold_events();
    let mut turn = agent.send("permission").await.unwrap();
    within(program.asked()).await;
    let early = opened(&agent);
    let waits = early.waits().unwrap();
    assert_eq!(waits.execution_id.as_str(), turn.run());
    program.let_events_go();
    let told = permission(&mut turn).await;
    assert_eq!(told.waits(), None);
    assert_eq!(told.id(), early.id());
    within(agent.reviews().deny(&early)).await.unwrap();
    assert_eq!(read(&mut turn).await, [text("no")]);
    assert_eq!(agent.reviews().opened(), Ok(Vec::new()));
    let late = within(agent.reviews().deny(&early)).await;
    assert_eq!(late, Err(ReviewError::NotWaiting));
}

#[tokio::test]
async fn spec_embed_035_an_agent_says_whether_it_stops_a_running_turn() {
    for (stopping, stops) in [(Stopping::Agrees, true), (Stopping::Cannot, false)] {
        let agent = Host::new().open(Asking::new().stopping(stopping)).await;
        assert!(!agent.about().stops_turns());
        within(agent.start()).await.unwrap();
        assert_eq!(agent.about().stops_turns(), stops);
    }
}

#[tokio::test]
async fn spec_embed_036_a_start_waits_for_what_the_host_makes_ready() {
    let (host, (is_ready, ready)) = (Host::new(), tokio::sync::oneshot::channel::<()>());
    let agent = host.open(stand_in([])).await;
    let started = agent.start_after(async { drop(ready.await) });
    assert_eq!(agent.state().phase(), Phase::Starting);
    assert!(!agent.state().may_hold_program());
    let turn = agent.send("hello").await.unwrap();
    let joined = agent.start();
    is_ready.send(()).unwrap();
    let (started, joined) = within(async { tokio::join!(started, joined) }).await;
    assert!(started.is_ok() && joined.is_ok());
    assert!(within(turn.result()).await.is_ok());
    within(agent.close(Close::Now)).await.unwrap();
}

#[tokio::test]
async fn spec_embed_036_a_close_ends_a_start_that_waits() {
    let host = Host::new();
    let agent = host.open(stand_in([])).await;
    let started = agent.start_after(std::future::pending());
    within(agent.close(Close::Now)).await.unwrap();
    let failed = within(started).await.unwrap_err();
    assert!(matches!(&failed, StartError::Failed { .. }), "{failed:?}");
    assert_eq!(failed.why(), &StartFault::Closed);
    assert_eq!(agent.state().phase(), Phase::Closed);
}
