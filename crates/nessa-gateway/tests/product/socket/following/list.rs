use super::*;
use crate::conversation::application::{
    ConversationSummaries, ShareGrantTransition, MAX_LISTED_CONVERSATIONS,
};
use crate::conversation::domain::ShareAccess;
use crate::product::following::{ConversationList, LIST_GATHERS};
use crate::product::shared_chat::{
    OpenedReplica, SharedCatalogue, SharedChats, SharedFileRead, SharedFileRequest,
};
use async_trait::async_trait;
use nessa_gateway_follows::{
    contract_tests::{log_contract, LogHarness, SourceHarness},
    Followed, Then,
};
use nessa_session_view::domain::{ConversationPreview, ConversationSummary};
use paired_lists::stored_row;
use tokio::sync::Mutex as AsyncMutex;
use super::held_list::HeldList;

async fn says(fixture: &SubscriptionFixture, chat: &ConversationId, said: &str, at: u64) {
    let preview = Some(ConversationPreview::new(said).unwrap());
    let summary = ConversationSummary::new(None, preview, at, false).unwrap();
    let stored = fixture.metadata.record(chat, summary, "default", None);
    stored.await.unwrap();
}

async fn archive(fixture: &SubscriptionFixture, chat: &ConversationId, archived: bool) {
    let request = Uuid::new_v4().to_string();
    let params =
        json!({"conversationId": chat.to_string(), "requestId": request, "archived": archived});
    let reply = fixture.call("conversation.archive", params).await;
    assert_eq!(reply["ok"], true, "{reply}");
}

struct Chats {
    fixture: SubscriptionFixture,
    chats: Vec<ConversationId>,
    said: u64,
}

struct Log {
    chats: AsyncMutex<Chats>,
    paired: bool,
}

impl Log {
    async fn chats(paired: bool) -> Chats {
        let mut fixture = SubscriptionFixture::new().await;
        if paired {
            fixture = fixture.with_devices(this_device(true));
            grants(&fixture.authority, &["sessions.history"]);
        }
        let mut chats = Vec::new();
        for at in 0..4 {
            chats.push(stored_row(&fixture, at, true).await);
        }
        Chats {
            fixture,
            chats,
            said: 10,
        }
    }

    async fn new(paired: bool) -> Self {
        Self {
            chats: AsyncMutex::new(Self::chats(paired).await),
            paired,
        }
    }
}

#[async_trait]
impl SourceHarness for Log {
    type Source = ConversationList;

    async fn follow(&self) -> ConversationList {
        let state = &self.chats.lock().await.fixture.state;
        ConversationList::new(state, &Uuid::new_v4().to_string(), false)
    }

    fn caller(&self) -> AuthenticatedSession {
        self.chats.try_lock().unwrap().fixture.session.clone()
    }

    async fn change(&self) -> String {
        let mut chats = self.chats.lock().await;
        chats.said += 1;
        let said = format!("said {}", chats.said);
        let chat = &chats.chats[chats.said as usize % chats.chats.len()];
        says(&chats.fixture, chat, &said, chats.said).await;
        said
    }
}

#[async_trait]
impl LogHarness for Log {
    async fn replace_the_store(&self) {
        *self.chats.lock().await = Self::chats(self.paired).await;
    }

    async fn change_the_reach(&self) -> bool {
        if self.paired {
            stored_row(&self.chats.lock().await.fixture, 1, true).await;
        }
        self.paired
    }
}

#[tokio::test]
async fn spec_follow_030_the_list_keeps_what_every_source_promises() {
    log_contract(&Log::new(false).await).await;
}

#[tokio::test]
async fn spec_follow_030_the_list_of_a_paired_gateway_keeps_what_every_source_promises() {
    log_contract(&Log::new(true).await).await;
}

#[tokio::test]
async fn spec_follow_030_a_client_goes_on_from_its_place_on_another_connection() {
    let fixture = SubscriptionFixture::new().await;
    let kept = stored_row(&fixture, 1, false).await;
    let gone = stored_row(&fixture, 2, false).await;
    let mut client = fixture.connect();
    let mut list = client.follow_list(json!({})).await;
    client.close().await;
    archive(&fixture, &gone, true).await;
    let new = stored_row(&fixture, 3, false).await;
    let mut client = fixture.connect();
    let on = client
        .follow_list(json!({"after": list.place, "archived": false}))
        .await;
    assert_eq!(on.starts, 0, "it goes on");
    assert_eq!(on.ids(), [new.to_string()].into());
    list = client.follow_list(json!({})).await;
    assert_eq!(list.ids(), [kept.to_string(), new.to_string()].into());
    let other = client
        .follow_list(json!({"after": list.place, "archived": true}))
        .await;
    assert_eq!(other.starts, 1, "a place of the list is none of the archive");
    assert_eq!(other.ids(), [gone.to_string()].into());
    client.close().await;
}

#[tokio::test]
async fn spec_follow_030_archived_chats_leave_one_list_and_join_the_other() {
    let fixture = SubscriptionFixture::new().await;
    let chat = stored_row(&fixture, 1, false).await;
    let mut client = fixture.connect();
    let mut active = client.follow_list(json!({})).await;
    let mut archived = client.follow_list(json!({"archived": true})).await;
    assert_eq!(active.ids(), [chat.to_string()].into());
    assert!(archived.ids().is_empty());
    archive(&fixture, &chat, true).await;
    client.list_moves(&mut active).await;
    assert!(active.ids().is_empty());
    archive(&fixture, &chat, false).await;
    client.list_until(&mut active, |list| !list.ids().is_empty()).await;
    assert_eq!((active.starts, archived.starts), (1, 1));
    client.close().await;
    let mut client = fixture.connect();
    archive(&fixture, &chat, true).await;
    archived = client
        .follow_list(json!({"after": archived.place, "archived": true}))
        .await;
    assert_eq!(archived.starts, 0);
    assert_eq!(archived.ids(), [chat.to_string()].into());
    client.close().await;
}

#[tokio::test]
async fn spec_follow_030_a_rename_reaches_the_list_and_the_view() {
    let fixture = SubscriptionFixture::new().await;
    fixture.turn("turn-1").await;
    fixture.settled_read(1).await;
    let mut listing = fixture.connect();
    let mut list = listing.follow_list(json!({})).await;
    assert_ne!(list.row(&fixture.id)["title"], "Lisbon in May");
    let mut viewing = fixture.connect();
    let view = viewing.subscribe("view", &fixture.id).await;
    let params = json!({
        "conversationId": fixture.id.to_string(),
        "requestId": "rename",
        "title": "Lisbon in May",
    });
    let renamed = fixture.call("conversation.rename", params).await;
    assert_eq!(renamed["payload"]["applied"], true, "{renamed}");
    let named = |list: &HeldList| list.row(&fixture.id)["title"] == "Lisbon in May";
    listing.list_until(&mut list, named).await;
    let named = |frame: &Value| frame["payload"]["view"]["title"] == "Lisbon in May";
    viewing.until(&view, named).await;
    listing.close().await;
    viewing.close().await;
}

#[tokio::test]
async fn spec_follow_030_a_wake_that_changes_no_row_tells_nothing() {
    let fixture = SubscriptionFixture::new().await;
    let quiet = fixture.seeded(1).await;
    let mut client = fixture.connect();
    let mut list = client.follow_list(json!({})).await;
    fixture.commit(&quiet).await;
    client.list_rests(&list).await;
    fixture.turn("turn-1").await;
    client.list_until(&mut list, |list| list.ids().len() == 1).await;
    client.close().await;
}

#[tokio::test]
async fn spec_follow_030_a_long_list_comes_in_parts_then_only_what_changed() {
    let fixture = SubscriptionFixture::new().await;
    let oldest = stored_row(&fixture, 1, false).await;
    for at in 0..=MAX_LISTED_CONVERSATIONS as u64 {
        stored_row(&fixture, 2 + at, false).await;
    }
    let mut client = fixture.connect();
    let mut list = client.follow_list(json!({})).await;
    assert_eq!(list.ids().len(), MAX_LISTED_CONVERSATIONS + 2);
    assert!(list.frames > 2, "it came in parts");
    let frames = list.frames;
    archive(&fixture, &oldest, true).await;
    client.list_moves(&mut list).await;
    assert_eq!(list.ids().len(), MAX_LISTED_CONVERSATIONS + 1);
    assert_eq!((list.frames, list.starts), (frames + 1, 1));
    client.close().await;
}

#[tokio::test]
async fn spec_follow_031_what_runs_is_told_as_it_starts_and_ends() {
    let fixture = SubscriptionFixture::new().await;
    fixture.turn("turn-1").await;
    fixture.settled_read(1).await;
    let mut client = fixture.connect();
    let mut list = client.follow_list(json!({})).await;
    client
        .list_until(&mut list, |list| list.doing(&fixture.id)["running"] == false)
        .await;
    let (release, gate) = tokio::sync::oneshot::channel();
    *fixture.provider.execution_gate.lock().unwrap() = Some(gate);
    fixture.turn("turn-2").await;
    client
        .list_until(&mut list, |list| list.doing(&fixture.id)["running"] == true)
        .await;
    let since = list.doing(&fixture.id)["runningSinceMs"].as_u64().unwrap();
    assert!(since <= list.server_now_ms());
    release.send(()).unwrap();
    client
        .list_until(&mut list, |list| list.doing(&fixture.id)["running"] == false)
        .await;
    assert_eq!(list.doing(&fixture.id).get("runningSinceMs"), None);
    assert_eq!(list.starts, 1);
    client.close().await;
}

#[tokio::test]
async fn spec_follow_031_a_running_turn_costs_a_few_reads_of_the_list() {
    let fixture = SubscriptionFixture::new().await;
    fixture.turn("turn-1").await;
    fixture.settled_read(1).await;
    let mut client = fixture.connect();
    let mut list = client.follow_list(json!({})).await;
    let mut arrivals = Vec::new();
    let from = Instant::now();
    for at in 0..40 {
        says(&fixture, &fixture.id, &format!("word {at}"), at).await;
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    while list.row(&fixture.id)["preview"] != "word 39" {
        client.list_moves(&mut list).await;
        arrivals.push(from.elapsed());
    }
    let most = from.elapsed().as_millis() / LIST_GATHERS.as_millis() + 1;
    assert!(arrivals.len() as u128 <= most, "{arrivals:?}");
    client.close().await;
}

#[tokio::test]
async fn spec_follow_031_what_runs_is_known_before_the_rows() {
    let fixture = SubscriptionFixture::new().await;
    let (release, gate) = tokio::sync::oneshot::channel();
    *fixture.provider.execution_gate.lock().unwrap() = Some(gate);
    fixture.turn("turn-1").await;
    let mut client = fixture.connect();
    let asked = json!({"followId": "list"});
    assert_eq!(client.ask("conversation.followList", asked).await["ok"], true);
    let mut kinds = Vec::new();
    loop {
        let told = client.told("list").await;
        let change = told["payload"]["change"].as_object().unwrap();
        kinds.extend(change.keys().cloned());
        if told["payload"]["more"] != true {
            break;
        }
    }
    assert_eq!(kinds, ["live", "shared", "rows"]);
    release.send(()).unwrap();
    client.close().await;
}

#[tokio::test]
async fn spec_follow_030_a_grant_changes_what_a_paired_gateway_is_told() {
    let fixture = SubscriptionFixture::new()
        .await
        .with_devices(this_device(true));
    grants(&fixture.authority, &["sessions.history"]);
    let shown = stored_row(&fixture, 1, true).await;
    let hidden = stored_row(&fixture, 2, false).await;
    let mut client = fixture.connect();
    let mut list = client.follow_list(json!({})).await;
    assert_eq!(list.ids(), [shown.to_string()].into());
    says(&fixture, &hidden, "not yours", 3).await;
    client.list_rests(&list).await;
    let read = ShareGrantTransition::Grant(ShareAccess::read());
    fixture.grant_on(&hidden, read).await;
    client.list_until(&mut list, |list| list.ids().len() == 2).await;
    fixture.grant_on(&shown, ShareGrantTransition::Revoke).await;
    client.list_until(&mut list, |list| list.ids().len() == 1).await;
    assert_eq!(list.ids(), [hidden.to_string()].into());
    client.close().await;
}

struct OneSharedChat;

#[async_trait]
impl SharedChats for OneSharedChat {
    async fn list(&self, archived: bool) -> Result<SharedCatalogue, ConversationError> {
        let rows = if archived {
            Vec::new()
        } else {
            vec![serde_json::from_value(json!({
                "conversationId": Uuid::from_u128(77).to_string(),
                "updatedAtMs": 1,
                "running": false,
                "archived": false,
                "origin": "Elsewhere",
            }))
            .unwrap()]
        };
        Ok(SharedCatalogue {
            rows,
            complete: true,
        })
    }

    async fn open(&self, _: &ConversationId) -> Result<Option<OpenedReplica>, ConversationError> {
        Ok(None)
    }

    async fn holds(&self, _: &ConversationId) -> Result<bool, ConversationError> {
        Ok(false)
    }

    async fn earlier(
        &self,
        _: &ConversationId,
        _: &ConversationBound,
        _: Option<&ConversationBound>,
    ) -> Result<Option<ConversationEarlier>, ConversationError> {
        Ok(None)
    }

    async fn read_file(
        &self,
        _: &ConversationId,
        _: SharedFileRequest,
    ) -> Result<SharedFileRead, ConversationError> {
        Ok(SharedFileRead::Elsewhere)
    }
}

#[tokio::test]
async fn spec_follow_031_who_sees_shared_chats_is_asked_at_every_read() {
    let fixture = SubscriptionFixture::new().await;
    let me = fixture.session.context();
    let owner = nessa_auth::domain::Owner::person(
        me.organization_id().clone(),
        me.principal_id().clone(),
    );
    let state = fixture.state.clone().with_catalogue_owner(owner);
    let state = state.with_shared_chats(Arc::new(OneSharedChat));
    let allowed = nessa_types::permissions::person_and(&[]);
    let other = SubscriptionFixture::new().await;
    let other = other.signed_in_as("someone-else", &allowed).await;
    let mut list = ConversationList::new(&state, "list", false);
    for (session, sees) in [
        (&fixture.session, 1),
        (&other.session, 0),
        (&fixture.session, 1),
    ] {
        let read = list.read(session, None).await.ok().unwrap();
        let Then::Rest { facts, .. } = read.then else {
            panic!("the list rests after a read");
        };
        let shared = facts.iter().find(|fact| fact["shared"].is_object());
        let chats = shared.unwrap()["shared"]["conversations"].as_array();
        assert_eq!(chats.unwrap().len(), sees);
    }
}
