//! Who answers, and what a list of reviews says while turns change.
use super::{
    fixtures::{Asking, Reading, Release},
    permission, question, read, text, within, Host,
};
use nessa_agent_domain::agent_execution::permissions::RefusalOutcome;
use nessa_agent_engine::agent_execution::hooks::{
    HookError, InvocationHook, InvocationObservationWindow, ProposedToolCall, ToolVerdict,
};
use nessa_agent_engine::handles::{Actor, Agent, AgentParts, Applied, Close, Review, ReviewError};
use std::sync::Arc;

/// Lists the reviews while the turn that asks ends, and the next one begins.
async fn listed_while_a_turn_ends(when: Reading, next: Option<&str>) -> Vec<Review> {
    let program = Asking::new();
    let agent = Host::new().start(program.clone()).await;
    let mut turn = agent.send("permission").await.unwrap();
    let review = permission(&mut turn).await;
    let mut behind = match next {
        Some(next) => Some(agent.send(next).await.unwrap()),
        None => None,
    };
    let gate = program.meeting_a_reader(when);
    let reviews = agent.reviews();
    let listing = tokio::task::spawn_blocking(move || reviews.list());
    let meeting = gate.clone();
    let met = tokio::task::spawn_blocking(move || meeting.wait());
    within(met).await.unwrap();
    within(agent.reviews().deny(&review)).await.unwrap();
    assert_eq!(read(&mut turn).await, [text("no")]);
    if let Some(behind) = &mut behind {
        question(behind).await;
    }
    let left = tokio::task::spawn_blocking(move || gate.wait());
    within(left).await.unwrap();
    within(listing).await.unwrap().unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_embed_026_a_list_does_not_fail_when_the_turn_changes() {
    for when in [Reading::Before, Reading::After] {
        assert_eq!(listed_while_a_turn_ends(when, None).await, []);
        let listed = listed_while_a_turn_ends(when, Some("question")).await;
        assert!(
            matches!(listed.as_slice(), [Review::Question(_)]),
            "{listed:?}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_embed_026_a_list_never_fails_while_turns_come_and_go() {
    let agent = Host::new().start(Asking::new()).await;
    let reviews = agent.reviews();
    let (done, mut stop) = tokio::sync::oneshot::channel::<()>();
    let reader = tokio::spawn(async move {
        let mut read = 0;
        while stop.try_recv() == Err(tokio::sync::oneshot::error::TryRecvError::Empty) {
            assert!(reviews.list().unwrap().len() <= 1);
            read += 1;
            tokio::task::yield_now().await;
        }
        read
    });
    for _ in 0..100 {
        let mut turn = agent.send("permission").await.unwrap();
        let review = permission(&mut turn).await;
        within(agent.reviews().allow_once(&review)).await.unwrap();
        assert!(within(turn.result()).await.is_ok());
    }
    done.send(()).unwrap();
    assert!(within(reader).await.unwrap() > 0);
}

#[tokio::test]
async fn spec_embed_026_a_review_is_listed_once_it_takes_an_answer() {
    for asks in ["permission", "question"] {
        let program = Asking::new();
        let agent = Host::new().start(program.clone()).await;
        program.hold_events();
        let mut turn = agent.send(asks).await.unwrap();
        within(program.asked()).await;
        assert_eq!(agent.reviews().list(), Ok(Vec::new()));
        program.let_events_go();
        while within(turn.next()).await.is_none() {}
        assert_eq!(agent.reviews().list().unwrap().len(), 1);
    }
}

struct Decides(ToolVerdict);
impl InvocationHook for Decides {
    fn before_permission_review(
        &self,
        _: &ProposedToolCall<'_>,
        _: &InvocationObservationWindow<'_>,
    ) -> Result<ToolVerdict, HookError> {
        Ok(self.0.clone())
    }
}

async fn deciding(host: &Host, program: &Asking, verdict: ToolVerdict) -> Agent {
    let agent = Agent::open(AgentParts {
        hooks: vec![Arc::new(Decides(verdict))],
        ..host.parts(Arc::new(program.clone())).await
    });
    let agent = agent.await.unwrap();
    within(agent.start()).await.unwrap();
    agent
}

#[tokio::test]
async fn spec_embed_026_a_review_is_listed_once_no_rule_answers_it() {
    let (host, program) = (Host::new(), Asking::new());
    let agent = deciding(&host, &program, ToolVerdict::Allow).await;
    program.rules(Release::Waits);
    let mut turn = agent.send("permission").await.unwrap();
    within(program.looking_up()).await;
    assert_eq!(agent.reviews().list(), Ok(Vec::new()));
    program.rules(Release::Works);
    permission(&mut turn).await;
    assert_eq!(agent.reviews().list().unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_embed_026_a_review_that_a_hook_refuses_is_never_listed() {
    let host = Host::new();
    let refused = ToolVerdict::refuse("not here", RefusalOutcome::Continue);
    let agent = deciding(&host, &Asking::new(), refused).await;
    for _ in 0..50 {
        host.storage
            .holding
            .send_replace(Some("PermissionRequested"));
        let mut turn = agent.send("permission").await.unwrap();
        within(host.storage.held()).await;
        assert_eq!(agent.reviews().list(), Ok(Vec::new()));
        host.storage.holding.send_replace(None);
        while !agent.state().unfinished().is_empty() {
            assert_eq!(agent.reviews().list(), Ok(Vec::new()));
            tokio::task::yield_now().await;
        }
        assert_eq!(read(&mut turn).await, [text("no")]);
    }
}

#[tokio::test]
async fn spec_embed_022_a_permission_is_withdrawn_with_a_reason() {
    let program = Asking::new();
    let agent = Host::new().start(program.clone()).await;
    let mut turn = agent.send("permission").await.unwrap();
    let review = permission(&mut turn).await;
    let reviews = agent.reviews();
    let unnamed = within(reviews.withdraw(&review, "")).await.unwrap_err();
    assert!(matches!(unnamed, ReviewError::Invalid(_)), "{unnamed:?}");
    assert_eq!(reviews.list().unwrap().len(), 1);
    within(reviews.withdraw(&review, "the task moved on"))
        .await
        .unwrap();
    assert_eq!(read(&mut turn).await, [text("withdrawn")]);
    let [sent] = program.sent().try_into().unwrap();
    assert!(sent.contains("the task moved on"), "{sent}");
    let late = within(reviews.withdraw(&review, "again"))
        .await
        .unwrap_err();
    assert_eq!(late, ReviewError::NotWaiting);
    assert_eq!(late.applied(), Applied::No);
    within(agent.close(Close::Now)).await.unwrap();
    let closed = within(reviews.withdraw(&review, "again")).await;
    assert_eq!(closed, Err(ReviewError::NotWaiting));
}

#[tokio::test]
async fn spec_embed_028_what_is_asked_is_recorded_as_theirs() {
    let host = Host::new();
    let program = Asking::new();
    let agent = host.start(program.clone()).await;
    let guest = agent.acting_as(Actor::new("guest", "phone").unwrap());
    let mut turn = guest.send("permission").await.unwrap();
    let review = permission(&mut turn).await;
    within(guest.reviews().deny(&review)).await.unwrap();
    assert!(within(turn.result()).await.is_ok());
    let turn = agent.send("only-deny").await.unwrap();
    assert_eq!(host.audit.naming(&["QueueAdmitted", "guest", "phone"]), 1);
    assert_eq!(host.audit.naming(&["QueueAdmitted", "owner"]), 1);
    let [denied] = program.sent().try_into().unwrap();
    assert!(denied.contains("guest"), "{denied}");
    within(guest.close(Close::Now)).await.unwrap();
    assert!(within(turn.result()).await.is_ok());
    assert!(Actor::new("", "test").is_err());
    assert!(Actor::new("owner", "").is_err());
}
