use super::held_list::HeldList;
use super::*;
use crate::conversation::application::{ConversationRepository, OwnerTransfer, TransferredWork};
use crate::conversation::application::{
    ConversationSummaries, ShareGrantTransition, MAX_LISTED_CONVERSATIONS,
};
use crate::conversation::domain::ShareAccess;
use crate::product::chat_access::tests::session_follows;
use crate::product::shared_chat::{
    OpenedReplica, SharedCatalogue, SharedChats, SharedFileRead, SharedFileRequest,
};
use async_trait::async_trait;
use nessa_agent_ports::agent_execution::commands::CreationStorage;
use nessa_auth::application::group_admin::{GroupClosure, GroupClosureReader};
use nessa_auth::application::owner_moves::OwnerMoves;
use nessa_auth::domain::{GroupId, Owner, OwnerRef};
use nessa_conversation_stores::infrastructure::CedarConversationAccessPolicy;
use nessa_gateway_follows::{
    contract_tests::{log_contract, LogHarness, SourceHarness},
    Followed, Place, Then,
};
use nessa_gateway_sessions::{ConversationList, LIST_GATHERS};
use nessa_session_view::domain::{ConversationPreview, ConversationSummary};
use nessa_session_view::view::{ConversationBound, ConversationEarlier};
use paired_lists::stored_row;
use tokio::sync::Mutex as AsyncMutex;

async fn says(fixture: &SubscriptionFixture, chat: &ConversationId, said: &str, at: u64) {
    let preview = Some(ConversationPreview::new(said).unwrap());
    let summary = ConversationSummary::new(None, preview, at, false).unwrap();
    let stored = fixture.metadata.record(chat, summary, "default", None);
    stored.await.unwrap();
}

async fn archive(fixture: &SubscriptionFixture, chat: &ConversationId, archived: bool) {
    let request = Uuid::new_v4().to_string();
    let params = json!({"sessionId": chat.to_string(), "requestId": request});
    let method = if archived {
        "sessions.archive"
    } else {
        "sessions.unarchive"
    };
    let reply = fixture.call(method, params).await;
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
        let chats = self.chats.lock().await;
        session_follows(&chats.fixture.state, Some(chats.fixture.metadata.clone()))
            .list(&Uuid::new_v4().to_string(), false)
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
async fn spec_follow_030_the_list_of_a_paired_device_keeps_what_every_source_promises() {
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
    assert_eq!(
        other.starts, 1,
        "a place of the list is none of the archive"
    );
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
    client
        .list_until(&mut active, |list| !list.ids().is_empty())
        .await;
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
    let follow = viewing.follow_view("view", &fixture.id).await;
    let params = json!({
        "sessionId": fixture.id.to_string(),
        "requestId": "rename",
        "title": "Lisbon in May",
    });
    let renamed = fixture.call("sessions.rename", params).await;
    assert_eq!(renamed["payload"]["applied"], true, "{renamed}");
    let named = |list: &HeldList| list.row(&fixture.id)["title"] == "Lisbon in May";
    listing.list_until(&mut list, named).await;
    let named = |frame: &Value| view(frame)["title"] == "Lisbon in May";
    viewing.until(&follow, named).await;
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
    client
        .list_until(&mut list, |list| list.ids().len() == 1)
        .await;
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
        .list_until(&mut list, |list| {
            list.doing(&fixture.id)["running"] == false
        })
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
        .list_until(&mut list, |list| {
            list.doing(&fixture.id)["running"] == false
        })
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
    assert_eq!(client.ask("sessions.followList", asked).await["ok"], true);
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
async fn spec_follow_030_a_grant_changes_what_a_paired_device_is_told() {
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
    client
        .list_until(&mut list, |list| list.ids().len() == 2)
        .await;
    fixture.grant_on(&shown, ShareGrantTransition::Revoke).await;
    client
        .list_until(&mut list, |list| list.ids().len() == 1)
        .await;
    assert_eq!(list.ids(), [hidden.to_string()].into());
    client.close().await;
}

#[derive(Default)]
struct OneSharedChat {
    can_not_be_read: AtomicBool,
}

#[async_trait]
impl SharedChats for OneSharedChat {
    async fn list(&self, archived: bool) -> Result<SharedCatalogue, ConversationError> {
        let rows = if archived {
            Vec::new()
        } else {
            vec![serde_json::from_value(json!({
                "sessionId": Uuid::from_u128(77).to_string(),
                "title": "Elsewhere",
                "preview": null,
                "createdAtMs": 1,
                "updatedAtMs": 1,
                "running": false,
                "archived": false,
            }))
            .unwrap()]
        };
        Ok(SharedCatalogue {
            rows,
            complete: !self.can_not_be_read.load(Ordering::Relaxed),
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

fn with_one_shared_chat(fixture: &SubscriptionFixture) -> (ProductRouteState, Arc<OneSharedChat>) {
    let me = fixture.session.context();
    let owner = Owner::person(me.organization_id().clone(), me.principal_id().clone());
    let state = fixture.state.clone().with_catalogue_owner(owner);
    let chats = Arc::new(OneSharedChat::default());
    (state.with_shared_chats(chats.clone()), chats)
}

async fn rests(
    list: &mut ConversationList,
    session: &AuthenticatedSession,
) -> (Vec<Value>, Option<Duration>) {
    let read = list.read(session, None).await.ok().unwrap();
    match read.then {
        Then::Rest {
            facts, look_again, ..
        } => (facts, look_again),
        Then::ReadOn(_) => panic!("the list rests after a read"),
    }
}

fn fact<'a>(facts: &'a [Value], kind: &str) -> &'a Value {
    let told = facts.iter().find(|fact| fact[kind].is_object());
    &told.unwrap()[kind]
}

#[tokio::test]
async fn spec_follow_031_shared_chats_that_can_not_be_read_are_asked_for_soon() {
    let fixture = SubscriptionFixture::new().await;
    let (state, chats) = with_one_shared_chat(&fixture);
    let mut list = session_follows(&state, Some(fixture.metadata.clone())).list("list", false);
    for complete in [false, true] {
        chats.can_not_be_read.store(!complete, Ordering::Relaxed);
        let (facts, look_again) = rests(&mut list, &fixture.session).await;
        assert_eq!(fact(&facts, "shared")["complete"], complete);
        assert_eq!(look_again.unwrap() < Duration::from_secs(60), !complete);
    }
}

#[tokio::test]
async fn spec_follow_031_every_start_says_what_time_it_is() {
    let fixture = SubscriptionFixture::new().await;
    let mut list =
        session_follows(&fixture.state, Some(fixture.metadata.clone())).list("list", false);
    let mut told = Vec::new();
    for _ in 0..2 {
        let (facts, _) = rests(&mut list, &fixture.session).await;
        told.push(fact(&facts, "live")["serverNowMs"].as_u64().unwrap());
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert!(told[0] < told[1], "{told:?}");
}

#[tokio::test]
async fn spec_follow_031_who_sees_shared_chats_is_asked_at_every_read() {
    let fixture = SubscriptionFixture::new().await;
    let (state, _) = with_one_shared_chat(&fixture);
    let allowed = nessa_types::permissions::person_and(&[]);
    let other = SubscriptionFixture::new().await;
    let other = other.signed_in_as("someone-else", &allowed).await;
    let mut list = session_follows(&state, Some(fixture.metadata.clone())).list("list", false);
    for (session, sees) in [
        (&fixture.session, 1),
        (&other.session, 0),
        (&fixture.session, 1),
    ] {
        let (facts, _) = rests(&mut list, session).await;
        let chats = fact(&facts, "shared")["sessions"].as_array();
        assert_eq!(chats.unwrap().len(), sees);
    }
}

async fn left(
    list: &mut ConversationList,
    fixture: &SubscriptionFixture,
    after: &mut Option<Place>,
) -> Vec<String> {
    let read = list
        .read(&fixture.session, after.as_ref())
        .await
        .ok()
        .unwrap();
    assert_eq!(read.start, after.is_none());
    if let Then::Rest { place, .. } = read.then {
        *after = place;
    }
    let told = read.changes.into_iter();
    told.filter_map(|row| Some(row.change["removed"].as_str()?.to_owned()))
        .collect()
}

async fn moves(fixture: &SubscriptionFixture, chats: &[ConversationId]) {
    let me = fixture.session.context();
    let transfer = OwnerTransfer {
        from: Owner::person(me.organization_id().clone(), me.principal_id().clone()),
        to: Owner::new(
            me.organization_id().clone(),
            OwnerRef::Group(GroupId::new("elsewhere").unwrap()),
        ),
        initiator: me.principal_id().clone(),
        surface: "panel".into(),
        action: "give".into(),
        at_ms: 5,
    };
    let moving = OwnerMoves::default().moving().await;
    for chat in chats {
        let moved = fixture.metadata.transfer(chat, &transfer, &moving).await;
        assert!(moved.unwrap());
    }
}

#[tokio::test]
async fn spec_follow_030_a_device_is_told_which_of_its_chats_moved_away() {
    let fixture = SubscriptionFixture::new().await;
    let fixture = fixture.with_devices(this_device(true));
    grants(&fixture.authority, &["sessions.history"]);
    let private = stored_row(&fixture, 1, false).await;
    let shared = stored_row(&fixture, 2, true).await;
    let newest = stored_row(&fixture, 3, true).await;
    let mut list =
        session_follows(&fixture.state, Some(fixture.metadata.clone())).list("list", false);
    let mut place = None;
    left(&mut list, &fixture, &mut place).await;
    moves(&fixture, &[private, shared.clone()]).await;
    let told = left(&mut list, &fixture, &mut place).await;
    assert_eq!(told, [shared.to_string()]);
    says(&fixture, &newest, "on", 9).await;
    assert!(left(&mut list, &fixture, &mut place).await.is_empty());
}

#[tokio::test]
async fn spec_follow_030_a_chat_that_is_not_on_the_list_is_told_once_at_most() {
    let fixture = SubscriptionFixture::new().await;
    let chat = stored_row(&fixture, 1, false).await;
    let mut archived =
        session_follows(&fixture.state, Some(fixture.metadata.clone())).list("archived", true);
    let mut place = None;
    left(&mut archived, &fixture, &mut place).await;
    let mut told = Vec::new();
    for at in 0..5 {
        says(&fixture, &chat, &format!("said {at}"), 10 + at).await;
        told.extend(left(&mut archived, &fixture, &mut place).await);
    }
    assert_eq!(told, [chat.to_string()]);
    for (now, leaves) in [(true, 0), (false, 1)] {
        archive(&fixture, &chat, now).await;
        assert_eq!(
            left(&mut archived, &fixture, &mut place).await.len(),
            leaves
        );
    }
}

#[tokio::test]
async fn spec_follow_031_one_read_answers_every_wake_before_it() {
    let fixture = SubscriptionFixture::new().await;
    let chats = [1, 2, 3].map(|at| stored_row(&fixture, at, false));
    let chats = futures_util::future::join_all(chats).await;
    let mut list =
        session_follows(&fixture.state, Some(fixture.metadata.clone())).list("list", false);
    let mut place = None;
    for _ in 0..2 {
        left(&mut list, &fixture, &mut place).await;
    }
    for chat in &chats {
        says(&fixture, chat, "again", 9).await;
    }
    left(&mut list, &fixture, &mut place).await;
    let more = tokio::time::timeout(Duration::from_millis(200), list.changed());
    assert!(more.await.is_err(), "what was read wakes nobody again");
}

struct OneTeam(GroupId);

impl GroupClosureReader for OneTeam {
    fn closure(&self, _: &OrganizationId, _: &PrincipalId) -> Result<GroupClosure, AccessError> {
        Ok(GroupClosure {
            revision: 1,
            groups: vec![self.0.clone()],
            stands_for: None,
        })
    }
}

#[tokio::test]
async fn spec_follow_030_a_chat_that_moves_to_a_team_and_back_stays_listed() {
    let team = GroupId::new("team").unwrap();
    let closure = Arc::new(OneTeam(team.clone()));
    let groups = closure.clone();
    let fixture = SubscriptionFixture::open_with_wiring(
        |metadata| metadata.clone(),
        |storage| storage.clone() as Arc<dyn CreationStorage>,
        move |_| {
            let policy = CedarConversationAccessPolicy::new().unwrap();
            Arc::new(policy.with_groups(groups))
        },
        move |_, _| crate::conversation::application::ConversationWiring {
            group_closure: Some(closure),
            chat_parts: Some(crate::conversation::application::ChatPartsWiring::disabled()),
            ..Default::default()
        },
    )
    .await;
    let me = fixture.session.context().clone();
    let mine = Owner::person(me.organization_id().clone(), me.principal_id().clone());
    let theirs = Owner::new(me.organization_id().clone(), OwnerRef::Group(team));
    let chat = stored_row(&fixture, 1, false).await;
    let give = |to: &Owner| {
        let who = caller(&fixture.session, Uuid::new_v4().to_string());
        let (work, to) = (TransferredWork::Conversation(chat.clone()), to.clone());
        let service = fixture.service.clone();
        async move {
            let moved = service.transfer_owner(&who, &work, to, None).await.unwrap();
            assert_eq!(moved.conversations, 1);
        }
    };
    for start in [&mine, &theirs] {
        let away = if start == &mine { &theirs } else { &mine };
        if start == &theirs {
            give(start).await;
        }
        let mut client = fixture.connect();
        let mut list = client.follow_list(json!({})).await;
        assert!(list.ids().contains(&chat.to_string()));
        let place = list.place.clone();
        give(away).await;
        client.list_moves(&mut list).await;
        assert!(list.ids().contains(&chat.to_string()), "moved once");
        give(start).await;
        client.list_moves(&mut list).await;
        assert!(list.ids().contains(&chat.to_string()), "moved back");
        client.close().await;
        let mut later = fixture.connect();
        let told = later.follow_list(json!({"after": place})).await;
        assert_eq!(told.starts, 0);
        assert_eq!(told.ids(), [chat.to_string()].into(), "moved while away");
        later.close().await;
    }
}

#[tokio::test]
async fn spec_follow_030_list_refresh_uses_bounded_bulk_reads_for_metadata_and_channels() {
    use crate::conversation::application::ChannelStore;
    use crate::conversation::domain::{
        Channel, ChannelDefaults, ChannelFolder, ChannelId, ChannelName, ChannelNotes,
        ChannelParts, ChannelPath, ChannelResources,
    };
    use nessa_conversation_stores::infrastructure::{LocalChannelFolders, LocalChannelStore};

    let kept_channels = Arc::new(std::sync::OnceLock::new());
    let store_channels = kept_channels.clone();
    let fixture = SubscriptionFixture::new_with_wiring(move |private, _| {
        let channels =
            Arc::new(LocalChannelStore::open(&private.join("channels.sqlite3")).unwrap());
        let _ = store_channels.set(channels.clone());
        crate::conversation::application::ConversationWiring {
            channels: Some(crate::conversation::application::ChannelsWiring {
                store: channels,
                folders: Arc::new(LocalChannelFolders::new(private, None).unwrap()),
            }),
            ..Default::default()
        }
    })
    .await;
    let private = fixture._directory.path().join("conversations");
    let channels = kept_channels.get().unwrap().clone();
    let channel_id = ChannelId::new("ch_aaaaaaaaaa").unwrap();
    channels
        .create(
            Channel::new(
                channel_id.clone(),
                Owner::person(
                    fixture.session.context().organization_id().clone(),
                    fixture.session.context().principal_id().clone(),
                ),
                ChannelParts {
                    name: ChannelName::new("Bulk list").unwrap(),
                    folder: ChannelFolder {
                        path: ChannelPath::new(private).unwrap(),
                        made: false,
                    },
                    defaults: ChannelDefaults {
                        agent: AgentId::CLAUDE,
                        model: ConversationModelId::new("test").unwrap(),
                        mode: ConversationApprovalMode::Ask,
                    },
                    notes: ChannelNotes::new("").unwrap(),
                    resources: ChannelResources::new(Vec::new()).unwrap(),
                },
                "bulk-channel".into(),
                1,
            )
            .unwrap(),
        )
        .await
        .unwrap();

    let mut active_ids = Vec::with_capacity(8);
    for index in 1..=8u64 {
        let id = stored_row(&fixture, index, false).await;
        channels.place(&id, &channel_id).await.unwrap();
        let reply = fixture
            .call("sessions.get", json!({"sessionId": id.to_string()}))
            .await;
        assert_eq!(reply["ok"], true, "{reply}");
        active_ids.push(id);
    }
    let mut archived_ids = Vec::with_capacity(4);
    for index in 9..=12u64 {
        let id = stored_row(&fixture, index, false).await;
        channels.place(&id, &channel_id).await.unwrap();
        archive(&fixture, &id, true).await;
        archived_ids.push(id);
    }

    let _ = fixture.metadata.take_listed_query_count();
    let _ = channels.take_channels_of_query_count();

    let mut client = fixture.connect();
    let active = client.follow_list(json!({})).await;
    assert_eq!(active.starts, 1);
    for id in &active_ids {
        assert_eq!(
            active.row(id)["projectId"],
            channel_id.as_str(),
            "active row keeps its channel placement"
        );
    }
    assert!(
        fixture.metadata.take_listed_query_count() <= 1,
        "active list refresh should bulk-read open chat metadata"
    );
    assert!(
        channels.take_channels_of_query_count() <= 2,
        "active list refresh should bulk-read channel placements"
    );

    let archived = client.follow_list(json!({"archived": true})).await;
    assert_eq!(archived.starts, 1);
    for id in &archived_ids {
        assert_eq!(
            archived.row(id)["projectId"],
            channel_id.as_str(),
            "archived row keeps its channel placement"
        );
    }
    assert!(
        fixture.metadata.take_listed_query_count() <= 1,
        "archived list refresh should bulk-read open chat metadata"
    );
    assert!(
        channels.take_channels_of_query_count() <= 2,
        "archived list refresh should bulk-read channel placements"
    );
    client.close().await;
}
