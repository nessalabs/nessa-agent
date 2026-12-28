use super::held_reports::{Desk, RESET_AFTER_MS};
use super::*;
use crate::application::{ListScope, Reader, TurnStanding};

const WORKING: TurnStanding = TurnStanding::Working {
    waits_for_person: false,
};

async fn standing(service: &ConversationService, id: &ConversationId, turn: &str) -> TurnStanding {
    service
        .turn_standing(id, &caller("answer"), turn)
        .await
        .unwrap()
}

async fn ended(service: &ConversationService, id: &ConversationId) -> TurnStanding {
    tokio::time::timeout(BOUND, async {
        loop {
            let now = standing(service, id, "work").await;
            if now != WORKING {
                return now;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the turn ends")
}

fn answers(durable: &Durable) {
    *durable.provider.execution_reply.lock().unwrap() = None;
    *durable
        .provider
        .execution_observation_failure
        .lock()
        .unwrap() = None;
    durable.provider.execution_updates.lock().unwrap().clear();
}

fn completed(turn: &str, text: &str) -> TurnStanding {
    TurnStanding::Ended {
        turn: turn.into(),
        outcome: "completed",
        text: Some(text.into()),
    }
}

fn failed() -> TurnStanding {
    TurnStanding::Ended {
        turn: "work".into(),
        outcome: "failed",
        text: None,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_answer_001_a_turn_is_followed_to_its_end() {
    let durable = Durable::new();
    let service = durable.start();
    let (id, release) = running_turn(&service, &durable).await;
    assert_eq!(standing(&service, &id, "work").await, WORKING);
    answers(&durable);
    release.send(()).unwrap();
    assert_eq!(
        ended(&service, &id).await,
        completed("work", "Response: Refactor the parser")
    );
    service.shutdown().await.unwrap();

    let later = durable.start();
    assert_eq!(
        standing(&later, &id, "work").await,
        completed("work", "Response: Refactor the parser")
    );
    later.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_phonealerts_010_how_the_last_turn_ended_is_told() {
    let durable = Durable::new();
    let service = durable.start();
    let (id, release) = running_turn(&service, &durable).await;
    let last = |who: ConversationCaller| {
        let (service, id) = (service.clone(), id.clone());
        async move { service.last_turn_standing(&id, &who).await }
    };
    let who = caller("look");
    let scope = ListScope {
        reader: &Reader::Owner,
        owner: &who.principal_id,
        policy: None,
    };
    let ids = [id.clone()];
    let ended_ms = || async {
        let rows = service.open_rows(who.clone(), false, &scope, &ids);
        rows.await.unwrap().remove(0).ended_ms
    };
    assert_eq!(ended_ms().await, None);
    assert_eq!(last(caller("answer")).await.unwrap(), WORKING);
    let stranger = ConversationCaller {
        principal_id: PrincipalId::new("stranger").unwrap(),
        ..caller("answer")
    };
    let refused = last(stranger).await;
    assert!(matches!(refused, Err(ConversationError::NotFound)));
    answers(&durable);
    release.send(()).unwrap();
    let end = ended(&service, &id).await;
    assert_eq!(last(caller("answer")).await.unwrap(), end);
    assert!(ended_ms().await.is_some());
    service.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_answer_001_no_such_turn() {
    let durable = Durable::new();
    let service = durable.start();
    let (id, release) = running_turn(&service, &durable).await;
    assert_eq!(
        standing(&service, &id, "other").await,
        TurnStanding::NoSuchTurn
    );
    let stranger = ConversationCaller {
        principal_id: PrincipalId::new("stranger").unwrap(),
        ..caller("answer")
    };
    let refused = service.turn_standing(&id, &stranger, "work").await;
    assert!(matches!(refused, Err(ConversationError::NotFound)));
    release.send(()).unwrap();
    service.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_answer_002_a_turn_a_restart_cut_off_has_not_ended() {
    let durable = Durable::new();
    let first = durable.start();
    let (id, release) = running_turn(&first, &durable).await;
    let stopping = {
        let first = first.clone();
        tokio::spawn(async move { first.shutdown().await })
    };
    detaching(&first, &id).await;
    release.send(()).unwrap();
    stopping.await.unwrap().unwrap();

    answers(&durable);
    let second = durable.start();
    assert_eq!(standing(&second, &id, "work").await, WORKING);
    let (open, opening) = tokio::sync::oneshot::channel();
    *durable.provider.open_gate.lock().unwrap() = Some(opening);
    let resuming = {
        let second = second.clone();
        tokio::spawn(async move { second.resume_unfinished().await })
    };
    durable.provider.opening.notified().await;
    let at_once = tokio::time::timeout(BOUND, standing(&second, &id, "work"));
    assert_eq!(at_once.await.expect("no wait for the agent"), WORKING);
    open.send(()).unwrap();
    resuming.await.unwrap().unwrap();
    let TurnStanding::Ended {
        turn,
        outcome,
        text,
    } = ended(&second, &id).await
    else {
        panic!("it ends");
    };
    let text = text.unwrap();
    assert_eq!(outcome, "completed");
    assert!(text.starts_with("Response: [Nessa restarted"), "{text}");
    assert_ne!(turn, "work");
    assert_eq!(standing(&second, &id, &turn).await, completed(&turn, &text));
    second.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_answer_002_a_continued_turn_ends_with_its_continuation() {
    let desk = Desk::new(true).await;
    let id = desk.limited().await;
    assert_eq!(standing(&desk.service, &id, "work").await, WORKING);
    let next = desk.schedule.open(&id.to_string()).await.unwrap().unwrap();
    answers(&desk.durable);
    desk.clock.0.fetch_add(RESET_AFTER_MS, Ordering::SeqCst);
    desk.service.deliver_due_scheduled().await;
    let text = format!("Response: {}", next.prompt);
    assert_eq!(
        ended(&desk.service, &id).await,
        completed(&next.execution_id, &text)
    );
    desk.service.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_answer_002_a_limit_that_is_not_planned_yet_is_no_end() {
    let mut desk = Desk::new(false).await;
    let id = desk.limited().await;
    assert_eq!(ended(&desk.service, &id).await, failed());
    desk.restart_with_schedule().await;
    assert_eq!(standing(&desk.service, &id, "work").await, WORKING);
    assert!(desk.schedule.open(&id.to_string()).await.unwrap().is_some());
    desk.service.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_answer_002_a_continuation_that_never_comes_ends_it() {
    let desk = Desk::new(true).await;
    let id = desk.limited().await;
    assert_eq!(standing(&desk.service, &id, "work").await, WORKING);
    desk.schedule
        .set_preference(false, crate::application::ScheduleActor::system(), 2)
        .await
        .unwrap();
    desk.service
        .reconcile_usage_limit_schedule(&id)
        .await
        .unwrap();
    assert_eq!(ended(&desk.service, &id).await, failed());
    desk.service.shutdown().await.unwrap();
}
