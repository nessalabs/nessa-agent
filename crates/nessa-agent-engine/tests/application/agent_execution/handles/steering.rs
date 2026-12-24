//! A message for the turn that runs.
use super::{
    fixtures::{Asking, Release, Steering},
    permission, read, stand_in, text, within, Host,
};
use nessa_agent_domain::agent_execution::executions::{ExecutionOutcome, Initiation};
use nessa_agent_engine::{
    agent_execution::{
        executions::{AfterSaveCheck, AfterSaveRefusal},
        providers::ApprovalMode,
    },
    handles::{
        Agent, Applied, Close, HostTurn, InputRefusal, NewTurn, Permission, SendError, Steered,
        Turn, TurnEvent,
    },
};
use std::{future::Future, pin::Pin, sync::Arc};

/// An agent whose turn "runs" waits on a person.
async fn running(program: &Asking) -> (Host, Agent, Turn, Permission) {
    let host = Host::new();
    let agent = host.start(program.clone()).await;
    let first = NewTurn::new("permission").id("runs");
    let mut turn = agent.send(first).await.unwrap();
    let review = permission(&mut turn).await;
    (host, agent, turn, review)
}

fn more() -> NewTurn {
    NewTurn::new("more").id("more")
}

async fn joined(agent: &Agent, message: NewTurn) -> Turn {
    match within(agent.steer(message)).await.unwrap() {
        Steered::Joined(turn) => turn,
        other => panic!("{other:?}"),
    }
}

async fn waits(agent: &Agent, message: NewTurn) -> Turn {
    match within(agent.steer(message)).await.unwrap() {
        Steered::Waits(turn) => turn,
        other => panic!("{other:?}"),
    }
}

async fn lost(agent: &Agent, message: NewTurn) -> SendError {
    within(agent.steer(message)).await.unwrap_err()
}

fn given(program: &Asking) -> usize {
    let sent = program.sent();
    sent.iter().filter(|sent| *sent == "steer more").count()
}

#[tokio::test]
async fn spec_embed_027_a_steer_joins_the_turn_that_runs() {
    let program = Asking::new().steering(Steering::Takes);
    let (_host, agent, mut runs, review) = running(&program).await;
    let mut turn = joined(&agent, more()).await;
    assert_eq!(turn.id(), "runs");
    assert_eq!(within(turn.next()).await, Some(TurnEvent::Skipped));
    joined(&agent, more()).await;
    assert_eq!(given(&program), 1);
    assert_eq!(agent.state().unfinished().len(), 1);
    let found = within(agent.turn("more")).await.unwrap();
    assert_eq!(found.id(), "runs");
    within(agent.reviews().allow_once(&review)).await.unwrap();
    assert_eq!(read(&mut runs).await, [text("yes")]);
    assert_eq!(read(&mut turn).await, [text("yes")]);
    assert_eq!(
        within(found.result()).await,
        Ok(ExecutionOutcome::Completed)
    );
}

#[tokio::test]
async fn spec_embed_027_a_steer_waits_first_when_it_cannot_join() {
    for steering in [Steering::Cannot, Steering::Declines] {
        let program = Asking::new().steering(steering);
        let (_host, agent, _runs, review) = running(&program).await;
        let _behind = agent.send(NewTurn::new("b").id("behind")).await.unwrap();
        let mut turn = waits(&agent, more()).await;
        assert_eq!(turn.id(), "more");
        waits(&agent, more()).await;
        assert_eq!(agent.queue().list().await, ["more", "behind"]);
        within(agent.reviews().allow_once(&review)).await.unwrap();
        let next = permission(&mut turn).await;
        assert_eq!(next.turn_id(), "more");
    }
    let host = Host::new();
    let agent = host.start(stand_in([])).await;
    let mut idle = waits(&agent, more()).await;
    assert_eq!(read(&mut idle).await, [text("more")]);
}

#[tokio::test]
async fn spec_embed_027_a_steer_never_joins_the_turn_of_somebody_else() {
    let program = Asking::new().steering(Steering::Takes);
    let (_host, agent, _runs, _) = running(&program).await;
    let grant = nessa_agent_domain::agent_execution::executions::GrantInitiator::new("grant", 1);
    let host = HostTurn::new(Initiation::grant(grant.unwrap()));
    waits(&agent, more().host(host)).await;
    assert_eq!(given(&program), 0);
}

#[tokio::test]
async fn spec_embed_027_a_steer_that_failed_says_whether_the_agent_may_have_it() {
    let program = Asking::new().steering(Steering::Busy);
    let (_host, agent, _runs, _) = running(&program).await;
    let busy = lost(&agent, more()).await;
    assert!(matches!(busy, SendError::NotHandedOver(_)), "{busy:?}");
    assert_eq!(busy.applied(), Applied::No);
    let again = lost(&agent, more()).await;
    assert!(matches!(again, SendError::NotHandedOver(_)), "{again:?}");
    assert_eq!(given(&program), 1);
    assert!(agent.queue().list().await.is_empty());

    let program = Asking::new().steering(Steering::Fails);
    let (_host, agent, _runs, _) = running(&program).await;
    let silent = lost(&agent, more()).await;
    assert!(matches!(silent, SendError::Unanswered), "{silent:?}");
    assert_eq!(silent.applied(), Applied::Unknown);

    let program = Asking::new().steering(Steering::Waits);
    let (_host, agent, _runs, _) = running(&program).await;
    let close = async {
        program.steered().await;
        agent.close(Close::Now).await.unwrap();
    };
    let (cut, ()) = within(async { tokio::join!(agent.steer(more()), close) }).await;
    let cut = cut.unwrap_err();
    assert!(matches!(cut, SendError::Unanswered), "{cut:?}");
}

#[tokio::test]
async fn spec_embed_027_a_steer_that_a_close_meets_before_the_agent_has_it_is_cut_off() {
    let program = Asking::new().steering(Steering::Takes);
    let (host, agent, _runs, _) = running(&program).await;
    program.release(Release::Waits);
    host.storage.holding.send_replace(Some("more"));
    let steer = {
        let agent = agent.clone();
        tokio::spawn(async move { agent.steer(more()).await.unwrap_err() })
    };
    within(host.storage.held()).await;
    let close = {
        let agent = agent.clone();
        tokio::spawn(async move { agent.close(Close::ForRestart).await })
    };
    within(program.releasing()).await;
    host.storage.holding.send_replace(None);
    program.release(Release::Works);
    let cut = within(steer).await.unwrap();
    assert!(matches!(cut, SendError::CutOff), "{cut:?}");
    assert_eq!(cut.applied(), Applied::Unknown);
    within(close).await.unwrap().unwrap();
    assert_eq!(given(&program), 0);
}

struct Check(Result<(), AfterSaveRefusal>);
impl AfterSaveCheck for Check {
    fn after_save<'a>(
        &'a self,
    ) -> Pin<Box<dyn Future<Output = Result<(), AfterSaveRefusal>> + Send + 'a>> {
        Box::pin(async { self.0 })
    }
}

#[tokio::test]
async fn spec_embed_027_a_host_checks_a_steer_after_it_was_saved() {
    let checked = |answer| {
        let mut host = HostTurn::new(Initiation::owner());
        host.check = Some(Arc::new(Check(answer)));
        more().host(host)
    };
    let program = Asking::new().steering(Steering::Takes);
    let (_host, agent, _runs, _) = running(&program).await;
    let refused = checked(Err(AfterSaveRefusal::Refused)).id("refused");
    let refused = lost(&agent, refused).await;
    assert!(matches!(refused, SendError::HostRefused), "{refused:?}");
    let unable = checked(Err(AfterSaveRefusal::Unavailable)).id("unable");
    let unable = lost(&agent, unable).await;
    assert!(matches!(unable, SendError::HostUnavailable), "{unable:?}");
    assert_eq!(unable.applied(), Applied::No);
    assert_eq!(given(&program), 0);
    joined(&agent, checked(Ok(()))).await;
    assert_eq!(given(&program), 1);
}

#[tokio::test]
async fn spec_embed_027_a_message_carries_files_and_the_mode_it_was_written_for() {
    let host = Host::new();
    let agent = host.start(Asking::new()).await;
    let other = NewTurn::new("hello").approval_mode(ApprovalMode::Full);
    let refused = agent.send(other).await.unwrap_err();
    assert!(
        matches!(refused, SendError::Refused(InputRefusal::AccessChanged)),
        "{refused:?}"
    );
    let relative = agent.send(NewTurn::new("read").file("notes.md")).await;
    assert!(matches!(
        relative.unwrap_err(),
        SendError::Refused(InputRefusal::Invalid(_))
    ));
    for text in ["read it", ""] {
        let message = NewTurn::new(text)
            .id(format!("file {text}"))
            .file("/tmp/notes.md")
            .approval_mode(ApprovalMode::Ask);
        agent.send(message.clone()).await.unwrap();
        agent.send(message).await.unwrap();
    }
    assert!(agent.send("").await.is_err());
    assert_eq!(agent.state().unfinished().len(), 2);
}
