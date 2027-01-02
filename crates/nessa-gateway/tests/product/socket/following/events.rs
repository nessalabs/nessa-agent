use super::*;
use crate::conversation::application::{conversation_session, ConversationCaller};
use crate::product::chat_access::tests::session_follows;
use async_trait::async_trait;
use nessa_agent_domain::agent_execution::executions::MessageChunk;
use nessa_agent_ports::agent_execution::{
    executions::ExecutionUpdate,
    sessions::{
        CommittedEventCursor, CommittedEventReader, EventFuture, EventRead, EventReadError,
        EventReadLimits, StreamIncarnation,
    },
};
use nessa_contract_sessions::{limits::MAX_FOLLOWED_EVENT_KINDS, shapes::SessionsFollowParams};
use nessa_gateway_follows::contract_tests::{log_contract, LogHarness, SourceHarness};
use nessa_gateway_follows::{Followed, NotRead, Place, Then};
use nessa_gateway_frame::follows::Admitted;
use nessa_gateway_sessions::{ChatEvents, MOST_EVENT_READERS};
use std::sync::atomic::AtomicUsize;
use tokio::sync::{Mutex as AsyncMutex, Semaphore};

fn source(fixture: &SubscriptionFixture, options: Value) -> ChatEvents {
    source_among(
        fixture,
        options,
        &Arc::new(Semaphore::new(1 + MOST_EVENT_READERS)),
    )
}

fn source_among(
    fixture: &SubscriptionFixture,
    options: Value,
    readers: &Arc<Semaphore>,
) -> ChatEvents {
    let mut asked = options;
    asked["followId"] = json!("events");
    asked["sessionId"] = json!(fixture.id.to_string());
    let asked: SessionsFollowParams = serde_json::from_value(asked).unwrap();
    session_follows(&fixture.state, None)
        .events(fixture.id.clone(), &asked, readers)
        .unwrap()
}

fn admitted_caller(
    session: &AuthenticatedSession,
    follow_id: String,
) -> Admitted<ConversationCaller> {
    Admitted {
        session: session.clone(),
        proof: caller(session, follow_id),
    }
}

struct Log {
    fixture: AsyncMutex<SubscriptionFixture>,
    caller: Admitted<ConversationCaller>,
    turns: AtomicUsize,
}

#[async_trait]
impl SourceHarness for Log {
    type Source = ChatEvents;

    async fn follow(&self) -> ChatEvents {
        let fixture = self.fixture.lock().await;
        source(&fixture, json!({"from": "first", "kinds": ["turn.ended"]}))
    }

    fn caller(&self) -> Admitted<ConversationCaller> {
        Admitted {
            session: self.caller.session.clone(),
            proof: self.caller.proof.clone(),
        }
    }

    async fn change(&self) -> String {
        let turn = format!("turn-{}", self.turns.fetch_add(1, Ordering::SeqCst));
        let fixture = self.fixture.lock().await;
        fixture.turn(&turn).await;
        fixture.turn_settled(&turn).await;
        turn
    }
}

#[async_trait]
impl LogHarness for Log {
    async fn replace_the_store(&self) {
        *self.fixture.lock().await = SubscriptionFixture::new().await;
    }

    async fn change_the_reach(&self) -> bool {
        false
    }
}

#[tokio::test]
async fn spec_follow_035_a_chats_events_keep_what_every_source_promises() {
    let fixture = SubscriptionFixture::new().await;
    let log = Log {
        caller: admitted_caller(&fixture.session, "events".into()),
        fixture: AsyncMutex::new(fixture),
        turns: AtomicUsize::new(0),
    };
    log_contract(&log).await;
}

impl Client {
    async fn follow_events(&mut self, id: &ConversationId, options: Value) -> String {
        let mut asked = options;
        let follow = Uuid::new_v4().to_string();
        asked["followId"] = json!(follow);
        asked["sessionId"] = json!(id.to_string());
        let answer = self.ask("sessions.follow", asked).await;
        assert_eq!(answer["ok"], true, "{answer}");
        follow
    }

    async fn through_end(&mut self, follow: &str, execution: &str) -> Vec<Value> {
        self.until(follow, |told| {
            let change = &told["payload"]["change"];
            change["kind"] == "turn.ended" && change["turnId"] == execution
        })
        .await
    }
}

fn changes(told: &[Value]) -> Vec<&Value> {
    let changes = told.iter().map(|told| &told["payload"]["change"]);
    changes.filter(|change| !change.is_null()).collect()
}

#[tokio::test]
async fn spec_follow_035_events_are_told_from_the_first_and_go_on_after_a_cut() {
    let fixture = SubscriptionFixture::new().await;
    fixture.turn("first").await;
    fixture.turn_settled("first").await;
    let mut client = fixture.connect();
    let follow = client
        .follow_events(&fixture.id, json!({"from": "first"}))
        .await;
    let told = client.through_end(&follow, "first").await;
    assert_eq!(told[0]["payload"]["whole"], true);
    let first = changes(&told);
    let lifecycle: Vec<_> = first
        .iter()
        .filter(|event| event["turnId"] == "first" && event["kind"] != "state.changed")
        .map(|event| event["kind"].as_str().unwrap())
        .collect();
    assert_eq!(lifecycle, ["turn.accepted", "turn.started", "turn.ended"]);
    for event in &first {
        assert!(event.get("text").is_none() && event.get("arguments").is_none());
    }
    let place = told.last().unwrap()["payload"]["place"].clone();
    client.close().await;

    let mut client = fixture.connect();
    let options = json!({"after": place, "from": "first"});
    let follow = client.follow_events(&fixture.id, options).await;
    fixture.turn("second").await;
    let told = client.through_end(&follow, "second").await;
    assert!(told.iter().all(|told| told["payload"]["whole"].is_null()));
    for event in changes(&told) {
        assert!(first.iter().all(|old| old["id"] != event["id"]), "{event}");
    }
    client.close().await;
}

#[tokio::test]
async fn spec_follow_036_without_from_only_new_events_of_the_asked_kinds_are_told() {
    let fixture = SubscriptionFixture::new().await;
    fixture.turn("old").await;
    fixture.turn_settled("old").await;
    let mut client = fixture.connect();
    let follow = client
        .follow_events(&fixture.id, json!({"kinds": ["turn.ended"]}))
        .await;
    let start = client.told(&follow).await["payload"].clone();
    assert_eq!(start["whole"], true, "{start}");
    assert!(start["change"].is_null() && start["place"].is_string());
    fixture.turn("new").await;
    let told = client.through_end(&follow, "new").await;
    let events = changes(&told);
    assert_eq!(events.len(), 1, "{told:?}");
    assert_eq!(events[0]["outcome"], "completed");
    client.close().await;
}

#[tokio::test]
async fn spec_follow_036_long_text_between_two_events_is_passed_over_quietly() {
    let fixture = SubscriptionFixture::new().await;
    let words = (0..64).map(|word| MessageChunk::text(format!("w{word} ")));
    fixture
        .provider
        .execution_updates
        .lock()
        .unwrap()
        .extend(words.map(ExecutionUpdate::Message));
    fixture.turn("long").await;
    fixture.turn_settled("long").await;
    let mut client = fixture.connect();
    let options = json!({"from": "first", "kinds": ["turn.ended"]});
    let follow = client.follow_events(&fixture.id, options).await;
    let told = client.through_end(&follow, "long").await;
    assert!(told.len() <= 2, "a start and the turn's end: {told:?}");
    client.close().await;
}

#[tokio::test]
async fn spec_follow_037_a_place_of_another_history_starts_afresh() {
    let fixture = SubscriptionFixture::new().await;
    fixture.turn("first").await;
    fixture.turn_settled("first").await;
    let mut client = fixture.connect();
    let options = json!({"from": "first", "kinds": ["turn.ended"]});
    let follow = client.follow_events(&fixture.id, options.clone()).await;
    let told = client.through_end(&follow, "first").await;
    let place = told.last().unwrap()["payload"]["place"].as_str().unwrap();
    let (gateway, cursor) = place.split_once('.').unwrap();
    let session = conversation_session(&fixture.id);
    let cursor = CommittedEventCursor::decode(&session, cursor).unwrap();
    let elsewhere = |incarnation: &str, position| {
        let incarnation = StreamIncarnation::new(incarnation).unwrap();
        let cursor = CommittedEventCursor::new(
            session.clone(),
            incarnation,
            position,
            cursor.change_index(),
        );
        format!("{gateway}.{}", cursor.encode())
    };
    for place in [
        elsewhere("another-history", cursor.position()),
        elsewhere(cursor.incarnation().as_str(), cursor.position() + 1_000),
        "nonsense".to_owned(),
    ] {
        let mut options = options.clone();
        options["after"] = json!(place);
        let follow = client.follow_events(&fixture.id, options).await;
        let told = client.through_end(&follow, "first").await;
        assert_eq!(told[0]["payload"]["whole"], true, "{place}: {told:?}");
    }
    client.close().await;
}

#[tokio::test]
async fn spec_follow_036_an_ill_formed_open_is_turned_down_before_any_work() {
    let fixture = SubscriptionFixture::new().await;
    let held = fixture.storage.committed_watches();
    let mut client = fixture.connect();
    for options in [
        json!({"kinds": []}),
        json!({"kinds": ["turn.ended", "turn.ended"]}),
        json!({"kinds": vec!["turn.ended"; MAX_FOLLOWED_EVENT_KINDS + 1]}),
        json!({"kinds": null}),
        json!({"kinds": "turn.ended"}),
        json!({"kinds": ["future.unknown"]}),
        json!({"after": null}),
        json!({"after": 7}),
        json!({"from": null}),
        json!({"from": "last"}),
        json!({"replay": true}),
    ] {
        let mut asked = options.clone();
        asked["followId"] = json!("bad");
        asked["sessionId"] = json!(fixture.id.to_string());
        let answer = client.ask("sessions.follow", asked).await;
        assert_eq!(answer["error"]["code"], "invalid_request", "{options}");
    }
    assert_eq!(fixture.storage.committed_watches(), held);
    client.close().await;
}

#[tokio::test]
async fn spec_follow_038_events_are_told_only_while_the_chat_may_be_read() {
    use crate::conversation::{application::ShareGrantTransition, domain::ShareAccess};

    let fixture = SubscriptionFixture::new()
        .await
        .with_devices(this_device(true));
    let mut client = fixture.connect();
    let follow = client.follow_events(&fixture.id, json!({})).await;
    assert_eq!(refusal(&client.told(&follow).await), "session_not_found");
    let share = ShareGrantTransition::Grant(ShareAccess::read());
    fixture.grant_to(share).await;
    let follow = client.follow_events(&fixture.id, json!({})).await;
    assert_eq!(client.told(&follow).await["payload"]["whole"], true);
    fixture.grant_to(ShareGrantTransition::Revoke).await;
    fixture.owner_turn("after-revoke").await;
    let ended = client.told(&follow).await;
    assert_eq!(refusal(&ended), "session_not_found");
    client.close().await;
}

struct Told {
    reads: Arc<AtomicUsize>,
    answers: fn(usize) -> Result<EventRead, EventReadError>,
}

impl CommittedEventReader for Told {
    fn read(&mut self, _: EventReadLimits) -> EventFuture<'_, EventRead> {
        let answer = (self.answers)(self.reads.fetch_add(1, Ordering::SeqCst));
        Box::pin(async move { answer })
    }
}

#[tokio::test]
async fn spec_follow_039_a_full_store_is_asked_again_and_a_gap_ends_the_follow() {
    let fixture = SubscriptionFixture::new().await;
    let caller = admitted_caller(&fixture.session, "events".into());
    let asked = |answers| {
        let reads = Arc::new(AtomicUsize::new(0));
        let reader = Told {
            reads: reads.clone(),
            answers,
        };
        (
            source(&fixture, json!({})).reading_from(Box::new(reader)),
            reads,
        )
    };
    let (mut events, reads) = asked(|read| match read {
        0 => Err(EventReadError::Capacity),
        _ => Ok(EventRead::Preparing),
    });
    assert!(matches!(
        events.read(&caller, None).await,
        Err(NotRead::Later(_))
    ));
    let read = events.read(&caller, None).await.unwrap();
    assert!(read.start && matches!(read.then, Then::ReadOn(None)));
    assert_eq!(reads.load(Ordering::SeqCst), 2);

    let (mut events, reads) = asked(|_| Err(EventReadError::Capacity));
    for _ in 0..6 {
        assert!(matches!(
            events.read(&caller, None).await,
            Err(NotRead::Later(_))
        ));
    }
    let full = events.read(&caller, None).await;
    assert!(matches!(full, Err(NotRead::Again(Some(_)))));
    assert_eq!(reads.load(Ordering::SeqCst), 7);

    for (error, code) in [
        (EventReadError::Unsupported, "events_unsupported"),
        (EventReadError::NotFound, "session_not_found"),
        (EventReadError::HistoryPruned, "event_history_pruned"),
        (EventReadError::ItemTooLarge, "event_too_large"),
    ] {
        let answers: fn(usize) -> _ = match error {
            EventReadError::Unsupported => |_| Err(EventReadError::Unsupported),
            EventReadError::NotFound => |_| Err(EventReadError::NotFound),
            EventReadError::HistoryPruned => |_| Err(EventReadError::HistoryPruned),
            _ => |_| Err(EventReadError::ItemTooLarge),
        };
        let (mut events, _) = asked(answers);
        match events.read(&caller, None).await {
            Err(NotRead::Refused(why)) => assert_eq!(why.code, code),
            _ => panic!("{code} ends the follow for good"),
        }
    }
    let (mut events, _) = asked(|_| Err(EventReadError::Closed));
    assert!(matches!(
        events.read(&caller, None).await,
        Err(NotRead::Again(_))
    ));
}

#[tokio::test]
async fn spec_follow_039_many_event_follows_hold_only_a_few_histories() {
    let fixture = SubscriptionFixture::new().await;
    let caller = admitted_caller(&fixture.session, "events".into());
    let readers = Arc::new(Semaphore::new(MOST_EVENT_READERS));
    let mut follows = Vec::new();
    for _ in 0..2 * MOST_EVENT_READERS {
        let mut events = source_among(&fixture, json!({"kinds": ["turn.ended"]}), &readers);
        let place = rested(&mut events, &caller, None).await.1;
        assert!(readers.available_permits() > 0, "one is left for the next");
        follows.push((events, place));
    }
    fixture.turn("turn").await;
    fixture.turn_settled("turn").await;
    for (events, place) in &mut follows {
        let (told, _) = rested(events, &caller, place.take()).await;
        assert_eq!(told, 1, "each still tells what was saved, once");
        assert!(readers.available_permits() > 0);
    }

    let taken = readers
        .clone()
        .acquire_many_owned(readers.available_permits() as u32);
    let taken = taken.await.unwrap();
    let mut late = source_among(&fixture, json!({}), &readers);
    let full = late.read(&caller, None).await;
    assert!(matches!(full, Err(NotRead::Later(_))));
    drop(taken);
    rested(&mut late, &caller, None).await;
}

async fn rested(
    events: &mut ChatEvents,
    caller: &Admitted<ConversationCaller>,
    mut place: Option<Place>,
) -> (usize, Option<Place>) {
    let mut told = 0;
    loop {
        let read = events.read(caller, place.as_ref()).await.unwrap();
        told += read.changes.len();
        match read.then {
            Then::ReadOn(at) => place = at,
            Then::Rest { place, .. } => return (told, place),
        }
    }
}
