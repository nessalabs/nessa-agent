use async_trait::async_trait;
use nessa_conversation::application::{ConversationCaller, VoiceRead};
use nessa_session_view::domain::ConversationId;
use nessa_session_view::view::{OwnerAsk, RaisedAccess};

use crate::voice::application::AutoPickPause;
use crate::voice::{DecisionsUnread, WaitingDecisions};

#[async_trait]
pub trait DecisionsHarness: Sync {
    fn person(&self, principal: &str, request_id: &str) -> ConversationCaller;

    fn decisions(&self) -> &dyn WaitingDecisions;

    fn pause(&self) -> &dyn AutoPickPause;

    async fn put(&self, owner: &ConversationCaller, ask: OwnerAsk) -> ConversationId;

    fn pause_ended_at(&self, chat: &ConversationId) -> Option<u64>;
}

pub fn an_ask(owner: &ConversationCaller, key: char, shown: bool) -> OwnerAsk {
    let choice = |label: &str| serde_json::json!({ "label": label, "consequence": "It stays so.", "undo": "easy" });
    serde_json::from_value(serde_json::json!({
        "askId": key.to_string().repeat(32),
        "question": "Keep the old endpoint?",
        "choices": [choice("Keep"), choice("Remove")],
        "recommended": 0,
        "reason": "Somebody still calls it.",
        "askedAtMs": 1,
        "shownAtMs": shown.then_some(2),
        "askedOf": owner.principal_id.as_str(),
    }))
    .expect("an ask")
}

pub async fn decisions_contract(harness: &dyn DecisionsHarness) {
    a_decision_waits_for_the_person_it_was_asked_of(harness).await;
    a_decision_asked_of_somebody_else_is_not_told(harness).await;
    a_decision_not_shown_yet_is_not_told(harness).await;
    a_request_for_more_access_is_not_told(harness).await;
    a_read_needs_the_decision_to_be_waiting_in_that_chat(harness).await;
    the_end_of_a_pause_never_moves_back(harness).await;
}

async fn chats(harness: &dyn DecisionsHarness, by: &ConversationCaller) -> Vec<ConversationId> {
    let waiting = harness.decisions().waiting(by).await.expect("it is read");
    waiting
        .into_iter()
        .map(|decision| decision.conversation_id)
        .collect()
}

async fn a_decision_waits_for_the_person_it_was_asked_of(harness: &dyn DecisionsHarness) {
    let owner = harness.person("asked", "waits");
    let decisions = harness.decisions();
    let ask = an_ask(&owner, 'a', true);

    assert!(chats(harness, &owner).await.is_empty());
    assert_eq!(
        decisions.chat_of(&owner, &ask.ask_id).await,
        Err(DecisionsUnread::NotWaiting)
    );

    let chat = harness.put(&owner, ask.clone()).await;
    assert_eq!(chats(harness, &owner).await, std::slice::from_ref(&chat));
    assert_eq!(decisions.chat_of(&owner, &ask.ask_id).await, Ok(chat));

    let stranger = harness.person("stranger", "waits");
    assert!(chats(harness, &stranger).await.is_empty());
    assert_eq!(
        decisions.chat_of(&stranger, &ask.ask_id).await,
        Err(DecisionsUnread::NotWaiting)
    );
}

async fn a_decision_asked_of_somebody_else_is_not_told(harness: &dyn DecisionsHarness) {
    let owner = harness.person("ada", "asked-of-bob");
    let bob = harness.person("bob", "asked-of-bob");
    let decisions = harness.decisions();
    let ask = an_ask(&bob, '9', true);
    let chat = harness.put(&owner, ask.clone()).await;
    let what = VoiceRead::Chat { skip: 0 };

    for person in [&owner, &bob] {
        assert!(chats(harness, person).await.is_empty());
        assert_eq!(
            decisions.chat_of(person, &ask.ask_id).await,
            Err(DecisionsUnread::NotWaiting)
        );
    }
    assert_eq!(
        decisions.read(&owner, &chat, &ask.ask_id, what).await,
        Err(DecisionsUnread::NotWaiting)
    );
}

async fn a_decision_not_shown_yet_is_not_told(harness: &dyn DecisionsHarness) {
    let owner = harness.person("unshown", "unshown");
    not_told(harness, &owner, an_ask(&owner, 'b', false)).await;
}

async fn a_request_for_more_access_is_not_told(harness: &dyn DecisionsHarness) {
    let owner = harness.person("raised", "raised");
    let ask = OwnerAsk {
        access: Some(RaisedAccess::Full),
        ..an_ask(&owner, '8', true)
    };
    not_told(harness, &owner, ask).await;
}

async fn not_told(harness: &dyn DecisionsHarness, owner: &ConversationCaller, ask: OwnerAsk) {
    let decisions = harness.decisions();
    let chat = harness.put(owner, ask.clone()).await;
    let what = VoiceRead::Chat { skip: 0 };

    assert!(chats(harness, owner).await.is_empty());
    assert_eq!(
        decisions.chat_of(owner, &ask.ask_id).await,
        Err(DecisionsUnread::NotWaiting)
    );
    assert_eq!(
        decisions.read(owner, &chat, &ask.ask_id, what).await,
        Err(DecisionsUnread::NotWaiting)
    );
}

async fn a_read_needs_the_decision_to_be_waiting_in_that_chat(harness: &dyn DecisionsHarness) {
    let owner = harness.person("reader", "read");
    let stranger = harness.person("stranger", "read");
    let decisions = harness.decisions();
    let ask = an_ask(&owner, 'c', true);
    let other = an_ask(&owner, 'd', true);
    let chat = harness.put(&owner, ask.clone()).await;
    harness.put(&owner, other.clone()).await;
    let what = || VoiceRead::Chat { skip: 0 };

    let answer = decisions.read(&owner, &chat, &ask.ask_id, what()).await;
    assert_eq!(answer.expect("it is read").refused, None);
    assert_eq!(
        decisions.read(&owner, &chat, &other.ask_id, what()).await,
        Err(DecisionsUnread::NotWaiting)
    );
    assert_eq!(
        decisions.read(&stranger, &chat, &ask.ask_id, what()).await,
        Err(DecisionsUnread::NotFound)
    );
}

async fn the_end_of_a_pause_never_moves_back(harness: &dyn DecisionsHarness) {
    let owner = harness.person("paused", "pause");
    let other = harness.person("another", "pause");
    let chat = harness.put(&owner, an_ask(&owner, 'e', true)).await;
    let theirs = harness.put(&other, an_ask(&other, 'f', true)).await;
    let asked_of_another = harness.put(&owner, an_ask(&other, '7', true)).await;
    let pause = harness.pause();
    let ended = |at_ms| pause.ended(&owner.organization_id, &owner.principal_id, at_ms);

    pause
        .began(&owner.organization_id, &owner.principal_id)
        .await;
    assert_eq!(harness.pause_ended_at(&chat), None);
    for (at_ms, kept) in [(20, 20), (10, 20), (30, 30)] {
        ended(at_ms).await.expect("it is kept");
        assert_eq!(harness.pause_ended_at(&chat), Some(kept));
    }
    assert_eq!(harness.pause_ended_at(&theirs), None);
    assert_eq!(harness.pause_ended_at(&asked_of_another), None);
}
