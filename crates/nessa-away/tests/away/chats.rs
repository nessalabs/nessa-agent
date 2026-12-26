use crate::support::*;
use async_trait::async_trait;
use nessa_agent_domain::agent_execution::sessions::{
    ExecutionSessionId, ProviderContext, SessionId,
};
use nessa_agent_ports::agent_execution::providers::ProviderIdentity;
use nessa_agent_ports::agent_execution::sessions::{
    CommittedEventData, EventRead, EventReadLimits, EventStart, SessionChange, SessionSaveUnit,
    SessionStorage,
};
use nessa_away::presentation::{ChatCopiesArea, ChatPlacesArea};
use nessa_away::{
    application::{
        chats::SaveLeaving, Asker, AwayRecords, ChatCopies, ChatMoves, ChatRecords, ChatsHere,
        Handed, Histories, MoveSettings,
    },
    domain::{AwayError, ChatCard, ChatRecord, ChatRuns},
    infrastructure::{FileChatRecords, MovedChats},
};
use nessa_away_core::Work;
use nessa_contract_machines::{
    methods::{
        ChatCopiesAdd, ChatCopiesClose, ChatCopiesGet, ChatCopiesOpen, ChatCopiesPack,
        ChatPlacesList, ChatPlacesMove,
    },
    shapes,
};
use nessa_conversation::application::{ConversationPlaces, PlacementError};
use nessa_conversation_core::{approval_mode::ApprovalMode, ConversationId};
use nessa_gateway_frame::{
    testing::{ask, owner, person, Happened, Said},
    Caller,
};
use nessa_session_store::{pack_history, unpack_history, HistoryFileError, RecordStorage};
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

pub struct StoredHistories(pub Arc<RecordStorage>);

fn session(chat: &str) -> Result<SessionId, AwayError> {
    SessionId::new(chat).map_err(|_| AwayError::NoSession)
}

fn not_carried(error: HistoryFileError) -> AwayError {
    match error {
        HistoryFileError::Disk(error) => AwayError::Record(error.to_string()),
        error => AwayError::History(error.to_string()),
    }
}

#[async_trait]
impl Histories for StoredHistories {
    async fn pack(&self, chat: &str, folder: &Path) -> Result<(), AwayError> {
        let packed = pack_history(self.0.as_ref(), session(chat)?, folder).await;
        packed.map_err(not_carried)
    }

    async fn unpack(&self, chat: &str, folder: &Path) -> Result<(), AwayError> {
        let unpacked = unpack_history(self.0.as_ref(), session(chat)?, folder).await;
        unpacked.map_err(not_carried)
    }
}

pub struct Side {
    pub cards: Mutex<Option<ChatCard>>,
    pub at_work: Mutex<bool>,
    pub agents: Mutex<Vec<String>>,
    pub began_here: AtomicBool,
    folder: Option<PathBuf>,
}

impl Side {
    fn new(card: Option<ChatCard>, folder: Option<PathBuf>) -> Arc<Self> {
        Arc::new(Self {
            cards: Mutex::new(card),
            at_work: Mutex::new(false),
            agents: Mutex::new(vec!["claude".into()]),
            began_here: AtomicBool::new(false),
            folder,
        })
    }

    fn quiet(&self) -> Result<(), AwayError> {
        if *self.at_work.lock().unwrap() {
            return Err(AwayError::AtWork);
        }
        Ok(())
    }
}

#[async_trait]
impl ChatsHere for Side {
    async fn agents(&self) -> Result<Vec<String>, AwayError> {
        Ok(self.agents.lock().unwrap().clone())
    }
    async fn card(&self, _: &str) -> Result<ChatCard, AwayError> {
        let card = self.cards.lock().unwrap().clone();
        card.ok_or(AwayError::NoSession)
    }
    async fn folder(&self, _: &str) -> Result<Option<PathBuf>, AwayError> {
        Ok(self.folder.clone())
    }
    async fn is_known(&self, _: &str) -> Result<bool, AwayError> {
        Ok(self.began_here.load(Ordering::SeqCst))
    }
    async fn may_move(&self, _: &str, who: &Asker<'_>) -> Result<bool, AwayError> {
        Ok(who.principal == "owner")
    }
    async fn may_leave(&self, _: &str) -> Result<(), AwayError> {
        self.quiet()
    }
    async fn leave(&self, _: &str, saved: SaveLeaving<'_>) -> Result<(), AwayError> {
        self.quiet()?;
        saved()
    }
    async fn settle(
        &self,
        _: &str,
        card: &ChatCard,
        _: Option<&str>,
        who: &str,
    ) -> Result<(), AwayError> {
        if who != "owner" {
            return Err(AwayError::NoSession);
        }
        *self.cards.lock().unwrap() = Some(card.clone());
        Ok(())
    }
}

fn card(model: &str) -> ChatCard {
    ChatCard {
        agent: "claude".into(),
        model: model.into(),
        approval_mode: ApprovalMode::Full,
    }
}

pub struct TheirBox {
    area: ChatCopiesArea,
    pub side: Arc<Side>,
    pub storage: Arc<RecordStorage>,
}

type Answered = Result<Value, Said>;

pub fn signed_in(principal: &str) -> Caller {
    owner(person(principal, "org"))
}

impl TheirBox {
    pub async fn asked(&self, caller: &Caller, method: &str, params: Value) -> Answered {
        let area = &self.area;
        match method {
            "chatCopies.get" => ask::<ChatCopiesGet>(area, caller, params).await,
            "chatCopies.add" => ask::<ChatCopiesAdd>(area, caller, params).await,
            "chatCopies.open" => ask::<ChatCopiesOpen>(area, caller, params).await,
            "chatCopies.close" => ask::<ChatCopiesClose>(area, caller, params).await,
            "chatCopies.pack" => ask::<ChatCopiesPack>(area, caller, params).await,
            "sessions.delete" => {
                *self.side.cards.lock().unwrap() = None;
                area.copies.forget(THREAD).await.unwrap();
                Ok(json!({}))
            }
            other => panic!("{other} isn't a method of a box"),
        }
    }
}

#[async_trait]
impl FarChats for TheirBox {
    async fn answer(&self, method: &str, params: &Value) -> Result<Value, AwayError> {
        let caller = signed_in("owner");
        self.asked(&caller, method, params.clone())
            .await
            .map_err(|(_, code, _)| AwayError::Refused(code.into()))
    }
}

struct Both {
    world: World,
    mac: Arc<Side>,
    storage: Arc<RecordStorage>,
    there: Arc<TheirBox>,
    moves: Arc<ChatMoves>,
    records: Arc<FileChatRecords>,
}

impl Both {
    async fn new() -> Self {
        let world = World::new();
        let at = world.dir.path().canonicalize().unwrap();
        let mac = Side::new(Some(card("a-model")), Some(world.project.clone()));
        let storage = Arc::new(RecordStorage::new(at.join("nessa/histories")).unwrap());
        let records = Arc::new(FileChatRecords::new(at.join("nessa/chats")));
        let there = {
            let side = Side::new(None, None);
            let storage = Arc::new(RecordStorage::new(at.join("cloud/histories")).unwrap());
            Arc::new(TheirBox {
                area: ChatCopiesArea {
                    copies: Arc::new(ChatCopies::new(
                        side.clone(),
                        Arc::new(StoredHistories(storage.clone())),
                        Handed::on_a_box(&world.cloud.root.join(THEIRS)),
                        Arc::new(FileChatRecords::new(at.join("cloud/chats"))),
                        world.notes.clone(),
                    )),
                },
                side,
                storage,
            })
        };
        *world.cloud.far.chats.lock().unwrap() = Some(there.clone());
        let mut both = Self {
            moves: moves(&world, &mac, &storage, &records),
            world,
            mac,
            storage,
            there,
            records,
        };
        both.says(true, "first").await;
        both.starts_again();
        both
    }

    fn starts_again(&mut self) {
        self.moves = moves(&self.world, &self.mac, &self.storage, &self.records);
    }

    async fn says(&self, here: bool, text: &str) {
        let storage = if here {
            &self.storage
        } else {
            &self.there.storage
        };
        say(storage.as_ref(), id(), text).await;
    }

    async fn said(&self, here: bool) -> Vec<String> {
        let storage = if here {
            &self.storage
        } else {
            &self.there.storage
        };
        said(storage.as_ref(), id()).await
    }

    fn record(&self) -> ChatRecord {
        ChatRecords::read(self.records.as_ref(), THREAD)
            .unwrap()
            .unwrap()
    }

    fn work(&self) -> (Work, u32) {
        match self.record().runs {
            ChatRuns::Ours { place, .. } => (place.work(), place.trips()),
            runs => panic!("{runs:?}"),
        }
    }

    async fn runs(&self) -> (bool, bool) {
        let there = self.there.area.copies.state(THREAD).await.unwrap().stands;
        let there = there == shapes::ChatCopyStands::Open;
        (self.record().may_run_here(), there)
    }

    async fn goes(&self) {
        self.moves.leave(THREAD, THEIRS, "owner").await.unwrap();
        self.moves.go_on(THREAD, "owner").await.unwrap();
        assert_eq!(self.runs().await, (false, true));
    }

    async fn comes_back(&self) {
        self.moves.come_home(THREAD, "owner").await.unwrap();
        self.moves.go_on(THREAD, "owner").await.unwrap();
        assert_eq!(self.runs().await, (true, false));
    }
}

async fn say(storage: &RecordStorage, id: SessionId, text: &str) {
    let lease = storage.open(id.clone()).await.unwrap();
    let loaded = lease.load().await.unwrap();
    let context = ProviderContext::recorded_after(ExecutionSessionId::new(text).unwrap(), 0);
    let change = match loaded.snapshot() {
        None => SessionChange::Opened {
            id,
            provider: ProviderIdentity::new("fixture", "model", "workspace").unwrap(),
            context,
        },
        Some(saved) => SessionChange::ProviderContext {
            before: saved.provider_context.clone(),
            after: context,
        },
    };
    let unit = SessionSaveUnit::new(vec![change]).unwrap();
    lease
        .save_changes(loaded.binding().clone(), vec![unit])
        .await
        .unwrap();
}

async fn said(storage: &RecordStorage, id: SessionId) -> Vec<String> {
    let limits = EventReadLimits::new(256, 1024 * 1024).unwrap();
    let mut events = storage.events(id, EventStart::Beginning).await.unwrap();
    let mut said = Vec::new();
    loop {
        match events.read(limits).await.unwrap() {
            EventRead::Preparing => {}
            EventRead::Idle(_) => return said,
            EventRead::Page(page) => said.extend(page.events().iter().filter_map(|event| {
                let CommittedEventData::Change(change) = event.data() else {
                    panic!("an event that can't be read");
                };
                let (SessionChange::Opened { context, .. }
                | SessionChange::ProviderContext { after: context, .. }) = change
                else {
                    return None;
                };
                context.recorded().map(|id| id.as_str().to_owned())
            })),
        }
    }
}

fn id() -> SessionId {
    SessionId::new(THREAD).unwrap()
}

fn moves(
    world: &World,
    mac: &Arc<Side>,
    storage: &Arc<RecordStorage>,
    records: &Arc<FileChatRecords>,
) -> Arc<ChatMoves> {
    Arc::new(ChatMoves::new(
        world.aways.clone(),
        mac.clone(),
        Arc::new(StoredHistories(storage.clone())),
        Handed::new(world.dir.path().join("nessa/chat-histories")),
        records.clone(),
        world.notes.clone(),
        MoveSettings {
            look_every: Duration::from_secs(1),
            first_wait: Duration::from_secs(1),
        },
    ))
}

#[tokio::test]
async fn spec_chatmove_002_a_chat_goes_and_comes_back_whole() {
    let both = Both::new().await;
    std::fs::write(both.world.project.join("app/new.txt"), "not committed\n").unwrap();
    both.goes().await;
    assert_eq!(both.work(), (Work::There, 1));
    assert_eq!(both.said(false).await, ["first"]);
    let there = both.world.there();
    let new = there.join("app/new.txt");
    assert_eq!(std::fs::read_to_string(new).unwrap(), "not committed\n");

    both.says(false, "second").await;
    std::fs::write(there.join("app/made.txt"), "made there\n").unwrap();
    *both.there.side.cards.lock().unwrap() = Some(card("another-model"));
    both.comes_back().await;
    assert_eq!(both.work(), (Work::Home, 2));
    assert_eq!(both.said(true).await, ["first", "second"]);
    let made = both.world.home().join("app/made.txt");
    assert_eq!(std::fs::read_to_string(made).unwrap(), "made there\n");
    assert!(!both.world.project.join("app/made.txt").exists());
    let model = both.mac.cards.lock().unwrap().clone().unwrap().model;
    assert_eq!(model, "another-model");

    both.says(true, "third").await;
    both.goes().await;
    assert_eq!(both.said(false).await, ["first", "second", "third"]);
    both.comes_back().await;
    assert_eq!(both.work(), (Work::Home, 4));
}

#[tokio::test]
async fn spec_chatmove_003_a_restart_at_every_step_carries_on() {
    for method in [
        "projects.create",
        "chatCopies.get",
        "chatCopies.add",
        "chatCopies.open",
        "chatCopies.close",
        "chatCopies.pack",
    ] {
        for after in [false, true] {
            let mut both = Both::new().await;
            let far = both.world.cloud.far.clone();
            let mut cut = 0;
            let loses = |far: &Far| match after {
                true => far.answers_lost.lock().unwrap().push(method),
                false => far.loses.lock().unwrap().push(method),
            };
            both.moves.leave(THREAD, THEIRS, "owner").await.unwrap();
            loses(&far);
            cut += u32::from(both.moves.go_on(THREAD, "owner").await.is_err());
            both.starts_again();
            both.moves.go_on(THREAD, "owner").await.unwrap();
            assert_eq!(both.runs().await, (false, true), "{method} {after}");
            both.says(false, "second").await;
            both.moves.come_home(THREAD, "owner").await.unwrap();
            if cut == 0 {
                far.loses.lock().unwrap().clear();
                far.answers_lost.lock().unwrap().clear();
                loses(&far);
            }
            cut += u32::from(both.moves.go_on(THREAD, "owner").await.is_err());
            both.starts_again();
            both.moves.go_on(THREAD, "owner").await.unwrap();
            assert_eq!(cut, 1, "{method} {after}");
            assert_eq!(both.runs().await, (true, false), "{method} {after}");
            assert_eq!(both.said(true).await, ["first", "second"]);
        }
    }
}

#[tokio::test]
async fn spec_chatmove_003_a_late_order_changes_nothing() {
    let both = Both::new().await;
    both.goes().await;
    both.comes_back().await;
    let copies = &both.there.area.copies;
    assert!(copies.open(THREAD, 1, "owner").await.is_err());
    assert_eq!(both.runs().await, (true, false));
    both.goes().await;
    assert!(copies.close(THREAD, 2, "owner").await.is_err());
    assert_eq!(both.runs().await, (false, true));
    copies.open(THREAD, 3, "owner").await.unwrap();
}

#[tokio::test]
async fn spec_chatmove_002_a_deleted_box_gives_the_chat_back_and_says_so() {
    let both = Both::new().await;
    both.goes().await;
    both.says(false, "second").await;
    both.world.cloud.boxes.lock().unwrap().clear();
    let back = both.moves.go_on(THREAD, "owner").await.unwrap();
    assert!(back.may_run_here());
    assert!(back.told.unwrap().contains("is gone"));
    assert_eq!(both.said(true).await, ["first"]);
    let kept = both.world.home().join("app/a.txt");
    assert_eq!(std::fs::read_to_string(kept).unwrap(), "one\n");
}

#[tokio::test]
async fn spec_chatmove_012_a_deleted_chat_is_deleted_there_too() {
    let both = Both::new().await;
    let moved = MovedChats::new(both.records.clone());
    moved.bind(&both.moves, &both.there.area.copies);
    let id = ConversationId::new(THREAD).unwrap();
    assert_eq!(moved.erase(&id).await, Ok(()));
    both.goes().await;
    assert_eq!(moved.read(&id).await, Err(PlacementError::Moved));

    let lost = AwayError::Lost("no answer".into());
    let far = &both.world.cloud.far;
    far.refuses.lock().unwrap().insert("sessions.delete", lost);
    assert_eq!(moved.erase(&id).await, Err(PlacementError::Unavailable));
    assert_eq!(moved.read(&id).await, Err(PlacementError::Moved));
    assert!(both.there.side.cards.lock().unwrap().is_some());

    far.refuses.lock().unwrap().clear();
    assert_eq!(moved.erase(&id).await, Ok(()));
    assert_eq!(*both.there.side.cards.lock().unwrap(), None);
    let there = both.there.area.copies.state(THREAD).await.unwrap();
    assert_eq!(there.stands, shapes::ChatCopyStands::None);
    assert_eq!(ChatRecords::read(both.records.as_ref(), THREAD), Ok(None));
    let notes = both.world.notes.0.lock().unwrap();
    assert_eq!(notes.last().unwrap().action, "chat_forgotten");
}

#[tokio::test]
async fn spec_chatmove_012_a_deleted_chat_waits_for_no_box_that_is_gone() {
    let both = Both::new().await;
    let moved = MovedChats::new(both.records.clone());
    moved.bind(&both.moves, &both.there.area.copies);
    both.goes().await;
    both.world.cloud.boxes.lock().unwrap().clear();
    let id = ConversationId::new(THREAD).unwrap();
    assert_eq!(moved.erase(&id).await, Ok(()));
    assert_eq!(ChatRecords::read(both.records.as_ref(), THREAD), Ok(None));
}

#[tokio::test]
async fn spec_chatmove_003_a_chat_the_box_was_not_told_to_open_opens_later() {
    let both = Both::new().await;
    let area = ChatPlacesArea {
        moves: both.moves.clone(),
    };
    let far = &both.world.cloud.far;
    let lost = AwayError::Lost("no answer".into());
    far.refuses.lock().unwrap().insert("chatCopies.open", lost);
    both.moves.leave(THREAD, THEIRS, "owner").await.unwrap();
    assert!(both.moves.go_on(THREAD, "owner").await.is_err());
    assert_eq!(both.work().0, Work::There);
    let list = || async {
        let list = ask::<ChatPlacesList>(&area, &signed_in("owner"), json!({})).await;
        list.unwrap()["items"][0]["work"].clone()
    };
    assert_eq!(list().await, "going");
    assert_eq!(both.runs().await, (false, false));

    far.refuses.lock().unwrap().clear();
    tokio::time::sleep(Duration::from_millis(1100)).await;
    both.moves.look().await;
    assert_eq!(list().await, "there");
    assert_eq!(both.runs().await, (false, true));
}

#[tokio::test]
async fn a_chat_that_comes_home_by_itself_is_still_the_persons() {
    let both = Both::new().await;
    both.goes().await;
    both.moves.come_home(THREAD, "owner").await.unwrap();
    both.moves.look().await;
    assert_eq!(both.work().0, Work::Home);
}

#[tokio::test]
async fn spec_chatmove_002_a_look_finds_that_the_box_is_gone() {
    let both = Both::new().await;
    both.goes().await;
    both.moves.look().await;
    assert_eq!(both.work().0, Work::There);
    both.world.cloud.boxes.lock().unwrap().clear();
    both.moves.look().await;
    assert_eq!(both.work().0, Work::Home);
}

#[tokio::test]
async fn spec_chatmove_005_a_chat_at_work_stays() {
    let both = Both::new().await;
    *both.mac.at_work.lock().unwrap() = true;
    let left = both.moves.leave(THREAD, THEIRS, "owner").await;
    assert_eq!(left, Err(AwayError::AtWork));
    assert_eq!(ChatRecords::read(both.records.as_ref(), THREAD), Ok(None));
    assert_eq!(both.world.records().list().unwrap().records, []);

    *both.mac.at_work.lock().unwrap() = false;
    both.goes().await;
    *both.there.side.at_work.lock().unwrap() = true;
    both.moves.come_home(THREAD, "owner").await.unwrap();
    let stays = both.moves.go_on(THREAD, "owner").await.unwrap();
    assert_eq!(both.work().0, Work::There);
    assert_eq!(stays.told, Some(AwayError::AtWork.to_string()));
    assert_eq!(both.runs().await, (false, true));
    *both.there.side.at_work.lock().unwrap() = false;
    both.comes_back().await;
}

#[tokio::test]
async fn spec_chatmove_006_what_a_box_lacks_is_named_before_the_chat_leaves() {
    let both = Both::new().await;
    both.there.side.agents.lock().unwrap().clear();
    let left = both.moves.leave(THREAD, THEIRS, "owner").await.unwrap_err();
    assert!(left.to_string().contains("claude"), "{left}");
    let older = AwayError::Refused("invalid_request".into());
    let refuses = &both.world.cloud.far.refuses;
    refuses.lock().unwrap().insert("chatCopies.get", older);
    let left = both.moves.leave(THREAD, THEIRS, "owner").await.unwrap_err();
    assert!(left.to_string().contains("Update Nessa"), "{left}");
    assert_eq!(ChatRecords::read(both.records.as_ref(), THREAD), Ok(None));
    assert_eq!(both.world.records().list().unwrap().records, []);
}

#[tokio::test]
async fn spec_chatmove_008_a_history_that_does_not_follow_is_refused() {
    let both = Both::new().await;
    both.goes().await;
    both.comes_back().await;
    both.says(false, "nobody saw this").await;
    both.says(true, "third").await;
    both.moves.leave(THREAD, THEIRS, "owner").await.unwrap();
    let went = both.moves.go_on(THREAD, "owner").await;
    assert!(matches!(went, Err(AwayError::History(_))), "{went:?}");
    assert_eq!(both.runs().await, (false, false));
    let back = both.moves.come_home(THREAD, "owner").await.unwrap();
    assert!(back.may_run_here());
    assert_eq!(both.said(true).await, ["first", "third"]);
}

#[tokio::test]
async fn spec_chatmove_013_a_move_can_be_called_off_until_the_chat_is_there() {
    let both = Both::new().await;
    both.moves.leave(THREAD, THEIRS, "owner").await.unwrap();
    let far = &both.world.cloud.far;
    far.loses.lock().unwrap().push("chatCopies.add");
    assert!(both.moves.go_on(THREAD, "owner").await.is_err());
    let back = both.moves.come_home(THREAD, "owner").await.unwrap();
    assert!(back.may_run_here());
    both.goes().await;
    both.comes_back().await;
}

#[tokio::test]
async fn a_move_is_called_off_while_a_step_of_it_runs() {
    let both = Both::new().await;
    both.moves.leave(THREAD, THEIRS, "owner").await.unwrap();
    let (reached, release) = both.world.cloud.far.holds("chatCopies.add");
    let going = {
        let moves = both.moves.clone();
        tokio::spawn(async move { moves.go_on(THREAD, "owner").await })
    };
    reached.notified().await;
    let back = both.moves.come_home(THREAD, "owner");
    let back = tokio::time::timeout(Duration::from_secs(10), back).await;
    assert!(back.unwrap().unwrap().may_run_here());
    going.await.unwrap().unwrap();
    drop(release);
    assert_eq!(both.runs().await, (true, false));
    both.goes().await;
    both.comes_back().await;
}

#[tokio::test]
async fn a_chat_that_began_on_a_machine_is_never_taken_for_a_copy() {
    let both = Both::new().await;
    both.there.side.began_here.store(true, Ordering::SeqCst);
    both.moves.leave(THREAD, THEIRS, "owner").await.unwrap();
    let went = both.moves.go_on(THREAD, "owner").await;
    assert!(matches!(went, Err(AwayError::Refused(_))), "{went:?}");
    assert_eq!(both.runs().await, (true, false));
    let kept = both.there.area.copies.state(THREAD).await.unwrap();
    assert_eq!(kept.stands, shapes::ChatCopyStands::None);
}

#[tokio::test]
async fn spec_chatmove_011_each_step_is_recorded_also_when_it_fails() {
    let both = Both::new().await;
    both.moves.leave(THREAD, THEIRS, "owner").await.unwrap();
    let far = &both.world.cloud.far;
    far.loses.lock().unwrap().push("chatCopies.add");
    assert!(both.moves.go_on(THREAD, "owner").await.is_err());
    both.moves.go_on(THREAD, "owner").await.unwrap();
    both.comes_back().await;
    let notes = both.world.notes.0.lock().unwrap();
    let about: Vec<_> = notes
        .iter()
        .filter(|note| note.action.starts_with("chat_") || note.action.starts_with("copy_"))
        .map(|note| (note.action, note.failure))
        .collect();
    assert_eq!(
        about,
        [
            ("chat_leaves", None),
            ("chat_step_failed", Some("lost")),
            ("copy_arrives", None),
            ("copy_held", None),
            ("chat_arrived", None),
            ("copy_opened", None),
            ("chat_runs_there", None),
            ("chat_turns_back", None),
            ("copy_closed", None),
            ("chat_came_home", None),
        ]
    );
    assert!(notes.iter().all(|note| note.initiator == "owner"));
}

fn asks(to: Option<&str>) -> Value {
    json!({ "requestId": "ask", "sessionId": THREAD, "boxId": to })
}

#[tokio::test]
async fn a_person_asks_for_a_move_and_sees_where_the_chat_runs() {
    let both = Both::new().await;
    let area = ChatPlacesArea {
        moves: both.moves.clone(),
    };
    let me = signed_in("owner");
    let nowhere = ask::<ChatPlacesList>(&area, &me, json!({})).await;
    assert_eq!(nowhere, Ok(json!({ "items": [], "complete": true })));
    let gone = ask::<ChatPlacesMove>(&area, &me, asks(Some(THEIRS))).await;
    let going = json!({
        "sessionId": THREAD,
        "work": "going",
        "boxId": THEIRS,
        "trouble": null,
        "told": null,
    });
    assert_eq!(gone, Ok(json!({ "place": going, "stays": null })));
    let again = ask::<ChatPlacesMove>(&area, &me, asks(Some(THEIRS))).await;
    assert_eq!(again, gone);
    both.moves.go_on(THREAD, "owner").await.unwrap();
    let there = ask::<ChatPlacesList>(&area, &me, json!({})).await.unwrap();
    assert_eq!(there["items"][0]["work"], "there");
    let back = ask::<ChatPlacesMove>(&area, &me, asks(None)).await.unwrap();
    assert_eq!(back["place"]["work"], "returning");
    both.moves.go_on(THREAD, "owner").await.unwrap();
    let here = ask::<ChatPlacesList>(&area, &me, json!({})).await.unwrap();
    assert_eq!(here["items"][0]["work"], "here");
    assert_eq!(here["items"][0]["boxId"], Value::Null);
}

#[tokio::test]
async fn a_chat_that_stays_says_why_and_nothing_was_changed() {
    let both = Both::new().await;
    let area = ChatPlacesArea {
        moves: both.moves.clone(),
    };
    *both.mac.at_work.lock().unwrap() = true;
    let stays = ask::<ChatPlacesMove>(&area, &signed_in("owner"), asks(Some(THEIRS))).await;
    let why = AwayError::AtWork.to_string();
    assert_eq!(stays, Ok(json!({ "place": null, "stays": why })));
    assert!(both.moves.read(THREAD).unwrap().is_none());
}

#[tokio::test]
async fn spec_chatmove_010_only_the_owner_moves_a_chat() {
    let both = Both::new().await;
    let area = ChatPlacesArea {
        moves: both.moves.clone(),
    };
    let other = signed_in("somebody-else");
    let asked = ask::<ChatPlacesMove>(&area, &other, asks(Some(THEIRS))).await;
    assert_eq!(asked, Err((Happened::Nothing, "session_not_found", None)));
    assert!(both.moves.read(THREAD).unwrap().is_none());
    both.goes().await;
    let seen = ask::<ChatPlacesList>(&area, &other, json!({})).await;
    assert_eq!(seen, Ok(json!({ "items": [], "complete": true })));
    let order = json!({ "requestId": "ask", "sessionId": THREAD, "trip": 1 });
    for method in ["chatCopies.open", "chatCopies.close", "chatCopies.pack"] {
        let asked = both.there.asked(&other, method, order.clone()).await;
        assert_eq!(asked, Err((Happened::Nothing, "copy_not_now", None)));
    }
    let chat = json!({ "sessionId": THREAD });
    let seen = both.there.asked(&other, "chatCopies.get", chat).await;
    assert_eq!(seen.unwrap()["stands"], "none");
    assert_eq!(both.runs().await, (false, true));
}
