use crate::{folders::folder_runs, support::*};
use async_trait::async_trait;
use nessa_agent_domain::agent_execution::sessions::{
    ExecutionSessionId, ProviderContext, SessionId,
};
use nessa_agent_ports::agent_execution::providers::ProviderIdentity;
use nessa_agent_ports::agent_execution::sessions::{
    CommittedEventData, EventRead, EventReadLimits, EventStart, SessionChange, SessionSaveUnit,
    SessionStorage,
};
use nessa_away::presentation::{ChatCopiesArea, ChatPlacesArea, FolderCallsArea};
use nessa_away::{
    application::{
        chats::SaveLeaving, Ask, Asker, AwayRecords, ChatCopies, ChatMoves, ChatRecords,
        ChatStands, ChatsHere, FolderCalls, FolderRuns, Handed, Histories, MoveSettings, Place,
    },
    domain::{AwayError, ChatCard, ChatRecord, ChatRoot, ChatRuns},
    infrastructure::{AwayThreads, FileChatRecords, MovedChats},
};
use nessa_away_core::{ChatPlace, Stands, Work};
use nessa_contract_machines::{
    methods::{
        FolderCallsAnswer, FolderCallsTake, SessionCopiesAdd, SessionCopiesClose,
        SessionCopiesDelete, SessionCopiesGet, SessionCopiesOpen, SessionCopiesPack,
        SessionPlacesList, SessionPlacesMove,
    },
    shapes,
};
use nessa_conversation::application::{ConversationPlaces, OtherMachines};
use nessa_conversation_core::{approval_mode::ApprovalMode, ConversationId};
use nessa_gateway_frame::{
    testing::{ask, owner, person, Happened, Said},
    Caller,
};
use nessa_session_store::{
    pack_history, unpack_history, unpack_history_as, HistoryFileError, RecordStorage,
};
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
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

    async fn unpack_as(&self, chat: &str, folder: &Path) -> Result<(), AwayError> {
        let unpacked = unpack_history_as(self.0.as_ref(), session(chat)?, folder).await;
        unpacked.map_err(not_carried)
    }

    async fn erase(&self, chat: &str) -> Result<(), AwayError> {
        let kept = self.0.open_existing(session(chat)?).await.unwrap();
        if let Some(kept) = kept {
            kept.erase().await.unwrap();
        }
        Ok(())
    }
}

pub struct Side {
    pub cards: Mutex<Option<ChatCard>>,
    pub at_work: Mutex<bool>,
    pub starts_work: AtomicBool,
    pub agents: Mutex<Option<Vec<String>>>,
    pub began_here: AtomicBool,
    pub deleted: AtomicBool,
    pub erases: AtomicBool,
    pub halts: AtomicUsize,
    pub crashes: AtomicUsize,
    pub unseen: AtomicBool,
    pub title: Mutex<Option<String>>,
    pub settles: Mutex<Vec<Option<String>>>,
    folder: Option<PathBuf>,
}

impl Side {
    pub fn new(card: Option<ChatCard>, folder: Option<PathBuf>) -> Arc<Self> {
        Arc::new(Self {
            cards: Mutex::new(card),
            at_work: Mutex::new(false),
            starts_work: AtomicBool::new(false),
            agents: Mutex::new(Some(vec!["claude".into()])),
            began_here: AtomicBool::new(false),
            deleted: AtomicBool::new(false),
            erases: AtomicBool::new(false),
            halts: AtomicUsize::new(0),
            crashes: AtomicUsize::new(0),
            unseen: AtomicBool::new(false),
            title: Mutex::default(),
            settles: Mutex::default(),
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
    async fn agents(&self) -> Result<Option<Vec<String>>, AwayError> {
        Ok(self.agents.lock().unwrap().clone())
    }
    async fn card(&self, _: &str) -> Result<ChatCard, AwayError> {
        let card = self.cards.lock().unwrap().clone();
        card.ok_or(AwayError::NoSession)
    }
    async fn root(&self, _: &str) -> Result<ChatRoot, AwayError> {
        Ok(ChatRoot {
            gateway: "the-mac".into(),
            project: "default".into(),
        })
    }
    async fn folder(&self, _: &str) -> Result<Option<PathBuf>, AwayError> {
        Ok(self.folder.clone())
    }
    async fn is_in_a_project(&self, _: &str) -> Result<bool, AwayError> {
        Ok(self.folder.is_some())
    }
    async fn title(&self, _: &str) -> Result<Option<String>, AwayError> {
        Ok(self.title.lock().unwrap().clone())
    }
    async fn entitle(&self, _: &str, title: &str) -> Result<(), AwayError> {
        *self.title.lock().unwrap() = Some(title.to_owned());
        Ok(())
    }
    async fn is_known(&self, _: &str) -> Result<bool, AwayError> {
        let has_card = self.cards.lock().unwrap().is_some();
        Ok(self.began_here.load(Ordering::SeqCst) || has_card)
    }
    async fn stands(&self, _: &str) -> Result<ChatStands, AwayError> {
        let crashes = self.crashes.load(Ordering::SeqCst);
        if crashes > 0 {
            self.crashes.store(crashes - 1, Ordering::SeqCst);
            panic!("the chat can't be looked at");
        }
        Ok(match self.deleted.load(Ordering::SeqCst) {
            false => ChatStands::Kept,
            true if self.erases.load(Ordering::SeqCst) => ChatStands::Deleted,
            true => ChatStands::Erased,
        })
    }
    async fn delete(&self, _: &str, who: &str) -> Result<(), AwayError> {
        if who != "owner" {
            return Err(AwayError::NoSession);
        }
        self.deleted.store(true, Ordering::SeqCst);
        Ok(())
    }
    async fn may_move(&self, _: &str, who: &Asker<'_>) -> Result<bool, AwayError> {
        if self.unseen.load(Ordering::SeqCst) {
            return Err(AwayError::Record("the disk is busy".into()));
        }
        Ok(who.principal == "owner" && !self.deleted.load(Ordering::SeqCst))
    }
    async fn may_move_from(
        &self,
        _: &str,
        sender: &str,
        who: &Asker<'_>,
    ) -> Result<bool, AwayError> {
        Ok(who.principal == sender && who.organization == "org")
    }
    async fn is_at_work(&self, _: &str) -> Result<bool, AwayError> {
        Ok(*self.at_work.lock().unwrap())
    }
    async fn may_leave(&self, _: &str) -> Result<(), AwayError> {
        self.quiet()?;
        if self.starts_work.load(Ordering::SeqCst) {
            *self.at_work.lock().unwrap() = true;
        }
        Ok(())
    }
    async fn halt(&self, _: &str, _: &str) -> Result<(), AwayError> {
        self.quiet()?;
        self.halts.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
    async fn leave(&self, _: &str, saved: SaveLeaving<'_>) -> Result<(), AwayError> {
        self.quiet()?;
        saved()
    }
    async fn settle(
        &self,
        _: &str,
        card: &ChatCard,
        project: Option<&str>,
        who: &str,
    ) -> Result<(), AwayError> {
        if self.deleted.load(Ordering::SeqCst) {
            return Err(AwayError::Record("it was deleted".into()));
        }
        self.settles
            .lock()
            .unwrap()
            .push(project.map(str::to_owned));
        if who != "owner" {
            return Err(AwayError::NoSession);
        }
        *self.cards.lock().unwrap() = Some(card.clone());
        Ok(())
    }
}

pub fn card(model: &str) -> ChatCard {
    ChatCard {
        agent: "claude".into(),
        model: model.into(),
        approval_mode: ApprovalMode::Full,
    }
}

pub struct TheirBox {
    pub area: ChatCopiesArea,
    pub folders: FolderCallsArea,
    pub records: Arc<FileChatRecords>,
    pub side: Arc<Side>,
    pub storage: Arc<RecordStorage>,
}

type Answered = Result<Value, Said>;

pub fn signed_in(principal: &str) -> Caller {
    owner(person(principal, "org"))
}

impl TheirBox {
    fn new(world: &World, machine: &str) -> Arc<Self> {
        let at = world.dir.path().canonicalize().unwrap().join(machine);
        let side = Side::new(None, None);
        let storage = Arc::new(RecordStorage::new(at.join("histories")).unwrap());
        let records = Arc::new(FileChatRecords::new(at.join("chats")));
        let copies = Arc::new(ChatCopies::new(
            side.clone(),
            Arc::new(StoredHistories(storage.clone())),
            Handed::on_a_box(&world.cloud.root.join(machine)),
            records.clone(),
            world.notes.clone(),
        ));
        let there = Arc::new(Self {
            folders: FolderCallsArea {
                calls: Arc::new(FolderCalls::new(records.clone())),
                copies: copies.clone(),
            },
            area: ChatCopiesArea { copies },
            records,
            side,
            storage,
        });
        let mut chats = world.cloud.far.chats.lock().unwrap();
        chats.insert(machine.into(), there.clone());
        let mut boxes = world.cloud.boxes.lock().unwrap();
        boxes.insert(machine.into(), Stands::MayRun);
        there
    }

    pub fn loses_its_record(&self) {
        ChatRecords::remove(self.records.as_ref(), THREAD).unwrap();
    }

    async fn stands(&self) -> shapes::SessionCopyStands {
        self.area.copies.state(THREAD).await.unwrap().stands
    }

    pub async fn asked(&self, caller: &Caller, method: &str, params: Value) -> Answered {
        let area = &self.area;
        match method {
            "sessionCopies.get" => ask::<SessionCopiesGet>(area, caller, params).await,
            "sessionCopies.add" => ask::<SessionCopiesAdd>(area, caller, params).await,
            "sessionCopies.open" => ask::<SessionCopiesOpen>(area, caller, params).await,
            "sessionCopies.close" => ask::<SessionCopiesClose>(area, caller, params).await,
            "sessionCopies.pack" => ask::<SessionCopiesPack>(area, caller, params).await,
            "sessionCopies.delete" => ask::<SessionCopiesDelete>(area, caller, params).await,
            "folderCalls.take" => ask::<FolderCallsTake>(&self.folders, caller, params).await,
            "folderCalls.answer" => ask::<FolderCallsAnswer>(&self.folders, caller, params).await,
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

pub struct Both {
    pub world: World,
    pub mac: Arc<Side>,
    storage: Arc<RecordStorage>,
    pub there: Arc<TheirBox>,
    pub moves: Arc<ChatMoves>,
    pub records: Arc<FileChatRecords>,
}

impl Both {
    fn no_folders(&self) -> Arc<FolderRuns> {
        folder_runs(self, Arc::default())
    }

    pub async fn new() -> Self {
        let world = World::new();
        let at = world.dir.path().canonicalize().unwrap();
        let mac = Side::new(Some(card("a-model")), Some(world.project.clone()));
        let storage = Arc::new(RecordStorage::new(at.join("nessa/histories")).unwrap());
        let records = Arc::new(FileChatRecords::new(at.join("nessa/chats")));
        let there = TheirBox::new(&world, THEIRS);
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
        let there = there == shapes::SessionCopyStands::Open;
        (self.record().may_run_here(), there)
    }

    async fn is_deleted(&self) {
        self.mac.deleted.store(true, Ordering::SeqCst);
        let moved = MovedChats::new(self.records.clone());
        moved.bind(&self.moves);
        let id = ConversationId::new(THREAD).unwrap();
        assert_eq!(moved.erase(&id).await, Ok(()));
    }

    fn kept(&self) -> Option<ChatRecord> {
        ChatRecords::read(self.records.as_ref(), THREAD).unwrap()
    }

    fn noted(&self, action: &str) -> usize {
        let notes = self.world.notes.0.lock().unwrap();
        notes.iter().filter(|note| note.action == action).count()
    }

    async fn waits(&self) {
        tokio::time::sleep(Duration::from_millis(1100)).await;
    }

    pub async fn goes(&self) {
        self.moves.leave(THREAD, THEIRS, "owner").await.unwrap();
        self.moves.go_on(THREAD).await.unwrap();
        assert_eq!(self.runs().await, (false, true));
    }

    pub fn sends_more(&self, how_many: usize) {
        let record = self.record();
        for number in 0..how_many {
            let chat = format!("00000000-0000-4000-8000-{number:012}");
            let record = ChatRecord {
                chat,
                ..record.clone()
            };
            ChatRecords::save(self.records.as_ref(), &record).unwrap();
        }
    }

    pub async fn comes_back(&self) {
        self.moves.come_home(THREAD, "owner").await.unwrap();
        self.moves.go_on(THREAD).await.unwrap();
        assert_eq!(self.runs().await, (true, false));
    }
}

pub async fn say(storage: &RecordStorage, id: SessionId, text: &str) {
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

pub async fn said(storage: &RecordStorage, id: SessionId) -> Vec<String> {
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

async fn is_erased(storage: &RecordStorage) -> bool {
    match storage.open_existing(id()).await.unwrap() {
        Some(kept) => kept.load().await.unwrap().snapshot().is_none(),
        None => true,
    }
}

fn id() -> SessionId {
    SessionId::new(THREAD).unwrap()
}

pub fn moves(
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
async fn spec_chatmove_002_a_move_wakes_the_box_once_for_all_its_steps() {
    let both = Both::new().await;
    both.moves.leave(THREAD, THEIRS, "owner").await.unwrap();
    let wakes = || *both.world.cloud.wakes.lock().unwrap();
    let before = wakes();
    both.moves.go_on(THREAD).await.unwrap();
    assert_eq!(wakes() - before, 1);
    assert_eq!(both.work(), (Work::There, 1));
}

#[tokio::test]
async fn spec_chatmove_003_a_connection_lost_between_steps_is_made_again() {
    let both = Both::new().await;
    both.moves.leave(THREAD, THEIRS, "owner").await.unwrap();
    let (reached, release) = both.world.cloud.far.holds("sessionCopies.add");
    let goes_on = both.moves.go_on(THREAD);
    let is_cut = async {
        reached.notified().await;
        let mut loses = both.world.cloud.far.loses.lock().unwrap();
        loses.push("sessionCopies.get");
        drop(loses);
        release.send(()).unwrap();
    };
    let (went, ()) = tokio::join!(goes_on, is_cut);
    assert_eq!(went.unwrap().trouble, None);
    assert_eq!(both.work(), (Work::There, 1));
}

#[tokio::test]
async fn spec_chatmove_002_a_box_removed_between_steps_is_found_gone_at_once() {
    for still_answers in [true, false] {
        let both = Both::new().await;
        both.moves.leave(THREAD, THEIRS, "owner").await.unwrap();
        let cloud = &both.world.cloud;
        let (reached, release) = cloud.far.holds("sessionCopies.add");
        let is_removed = async {
            reached.notified().await;
            cloud.boxes.lock().unwrap().clear();
            if !still_answers {
                cloud.far.loses.lock().unwrap().push("sessionCopies.get");
            }
            release.send(()).unwrap();
        };
        let (went, ()) = tokio::join!(both.moves.go_on(THREAD), is_removed);
        assert_eq!(went.unwrap().trouble, None);
        assert_eq!(both.work().0, Work::Home);
        assert_eq!(both.runs().await, (true, false));
    }
}

#[tokio::test]
async fn spec_chatmove_003_a_box_silent_at_the_first_look_is_asked_once_more() {
    let both = Both::new().await;
    both.moves.leave(THREAD, THEIRS, "owner").await.unwrap();
    let far = &both.world.cloud.far;
    far.loses.lock().unwrap().push("sessionCopies.get");
    let went = both.moves.go_on(THREAD).await.unwrap();
    assert_eq!(went.trouble, None);
    assert_eq!(both.work(), (Work::There, 1));
}

#[tokio::test]
async fn spec_chatmove_001_a_silent_box_is_asked_once_more_before_a_chat_stays() {
    let both = Both::new().await;
    let far = &both.world.cloud.far;
    far.loses.lock().unwrap().push("sessionCopies.get");
    both.goes().await;
}

#[tokio::test]
async fn spec_chatmove_003_a_restart_at_every_step_carries_on() {
    for method in [
        "projects.create",
        "sessionCopies.get",
        "sessionCopies.add",
        "sessionCopies.open",
        "sessionCopies.close",
        "sessionCopies.pack",
    ] {
        for after in [false, true] {
            let mut both = Both::new().await;
            let far = both.world.cloud.far.clone();
            let mut cut = 0;
            let is_asked_again = method == "sessionCopies.get";
            let times = if is_asked_again { 2 } else { 1 };
            let loses = |far: &Far| {
                let list = if after { &far.answers_lost } else { &far.loses };
                list.lock().unwrap().extend(vec![method; times]);
            };
            both.moves.leave(THREAD, THEIRS, "owner").await.unwrap();
            loses(&far);
            cut += u32::from(both.moves.go_on(THREAD).await.is_err());
            both.starts_again();
            both.moves.go_on(THREAD).await.unwrap();
            assert_eq!(both.runs().await, (false, true), "{method} {after}");
            both.says(false, "second").await;
            both.moves.come_home(THREAD, "owner").await.unwrap();
            if cut == 0 {
                far.loses.lock().unwrap().clear();
                far.answers_lost.lock().unwrap().clear();
                loses(&far);
            }
            cut += u32::from(both.moves.go_on(THREAD).await.is_err());
            both.starts_again();
            both.moves.go_on(THREAD).await.unwrap();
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
    let back = both.moves.go_on(THREAD).await.unwrap();
    assert!(back.may_run_here());
    assert!(back.told.unwrap().contains("is gone"));
    assert_eq!(both.said(true).await, ["first"]);
    let kept = both.world.home().join("app/a.txt");
    assert_eq!(std::fs::read_to_string(kept).unwrap(), "one\n");
}

#[tokio::test]
async fn spec_chatmove_012_a_deleted_chat_is_deleted_there_too() {
    let both = Both::new().await;
    both.goes().await;
    let lost = AwayError::Lost("no answer".into());
    let far = &both.world.cloud.far;
    far.refuses
        .lock()
        .unwrap()
        .insert("sessionCopies.delete", lost);
    both.is_deleted().await;
    both.moves.look().await;
    assert!(both.kept().unwrap().trouble.is_some());
    let area = ChatPlacesArea {
        moves: both.moves.clone(),
        folders: both.no_folders(),
    };
    let list = ask::<SessionPlacesList>(&area, &signed_in("owner"), json!({})).await;
    assert_eq!(list, Ok(json!({ "items": [], "complete": true })));
    assert_eq!(both.there.stands().await, shapes::SessionCopyStands::Open);

    both.waits().await;
    both.moves.look().await;
    assert!(both.there.side.deleted.load(Ordering::SeqCst));
    assert_eq!(both.there.stands().await, shapes::SessionCopyStands::None);
    assert_eq!(both.kept(), None);
    for storage in [&both.storage, &both.there.storage] {
        assert!(is_erased(storage).await);
    }
    let notes = both.world.notes.0.lock().unwrap();
    assert_eq!(notes.last().unwrap().action, "chat_forgotten");
}

#[tokio::test]
async fn spec_chatmove_012_every_box_it_was_on_forgets_a_deleted_chat() {
    let both = Both::new().await;
    let another = TheirBox::new(&both.world, ANOTHER);
    both.goes().await;
    both.comes_back().await;
    both.moves.leave(THREAD, ANOTHER, "owner").await.unwrap();
    both.moves.go_on(THREAD).await.unwrap();
    assert_eq!(another.stands().await, shapes::SessionCopyStands::Open);
    assert_eq!(both.there.stands().await, shapes::SessionCopyStands::Held);
    both.is_deleted().await;
    both.moves.look().await;
    for there in [&both.there, &another] {
        assert_eq!(there.stands().await, shapes::SessionCopyStands::None);
        assert!(is_erased(&there.storage).await);
    }
    assert_eq!(both.kept(), None);
}

#[tokio::test]
async fn spec_chatmove_012_a_chat_deleted_before_it_arrived_leaves_nothing_there() {
    let both = Both::new().await;
    both.moves.leave(THREAD, THEIRS, "owner").await.unwrap();
    let far = &both.world.cloud.far;
    far.loses.lock().unwrap().push("sessionCopies.add");
    assert!(both.moves.go_on(THREAD).await.is_err());
    let handed = both.world.cloud.root.join(THEIRS).join("nessa-chats");
    let carried = || std::fs::read_dir(&handed).unwrap().count();
    assert_eq!(carried(), 1);
    both.is_deleted().await;
    both.waits().await;
    both.moves.look().await;
    assert_eq!(carried(), 0);
    assert_eq!(both.kept(), None);
}

#[tokio::test]
async fn spec_chatmove_012_a_delete_ends_a_move_on_its_way() {
    let both = Both::new().await;
    both.moves.leave(THREAD, THEIRS, "owner").await.unwrap();
    let (reached, release) = both.world.cloud.far.holds("sessionCopies.add");
    let looking = {
        let moves = both.moves.clone();
        tokio::spawn(async move { moves.look().await })
    };
    reached.notified().await;
    both.is_deleted().await;
    let looked = tokio::time::timeout(Duration::from_secs(10), looking).await;
    looked.unwrap().unwrap();
    drop(release);
    both.moves.look().await;
    assert_eq!(both.kept(), None);
    assert_eq!(both.there.stands().await, shapes::SessionCopyStands::None);
}

#[tokio::test]
async fn spec_chatmove_012_a_deleted_chat_waits_for_no_box_that_is_gone() {
    let both = Both::new().await;
    both.goes().await;
    both.world.cloud.boxes.lock().unwrap().clear();
    both.is_deleted().await;
    both.moves.look().await;
    assert_eq!(both.kept(), None);
}

#[tokio::test]
async fn a_copy_deleted_on_the_box_itself_is_cleared_there() {
    let both = Both::new().await;
    both.goes().await;
    both.there.area.copies.forget_deleted().await;
    assert_eq!(both.there.stands().await, shapes::SessionCopyStands::Open);
    both.there.side.deleted.store(true, Ordering::SeqCst);
    both.there.area.copies.forget_deleted().await;
    assert_eq!(both.there.stands().await, shapes::SessionCopyStands::None);
}

#[tokio::test]
async fn spec_chatmove_005_a_chat_that_begins_work_as_it_leaves_stays_as_it_was() {
    let both = Both::new().await;
    both.mac.starts_work.store(true, Ordering::SeqCst);
    let left = both.moves.leave(THREAD, THEIRS, "owner").await;
    assert_eq!(left, Err(AwayError::AtWork));
    assert_eq!(both.kept(), None);
    assert_eq!(both.world.records().list().unwrap().records, []);

    both.mac.starts_work.store(false, Ordering::SeqCst);
    *both.mac.at_work.lock().unwrap() = false;
    both.goes().await;
}

#[tokio::test]
async fn a_folder_made_for_a_move_that_never_began_is_not_used() {
    let both = Both::new().await;
    let runs = ChatRuns::Ours {
        place: ChatPlace::at_home(),
        machine: THEIRS.into(),
    };
    let record = ChatRecord::new(THREAD, runs, "owner");
    ChatRecords::save(both.records.as_ref(), &record).unwrap();
    let place = Ask {
        thread: THREAD.into(),
        place: Place::Machine(THEIRS.into()),
        folder: Some(both.world.project.clone()),
        agent: "claude".into(),
        who: "owner".into(),
    };
    both.world.aways.place_chat(place).await.unwrap();
    let threads = AwayThreads::new(both.world.aways.clone(), both.records.clone());
    let chat = ConversationId::new(THREAD).unwrap();
    assert_eq!(threads.own_folder(&chat).unwrap(), None);
    assert!(threads.environment(&chat).unwrap().is_none());

    std::fs::write(both.world.project.join("app/new.txt"), "later\n").unwrap();
    both.goes().await;
    let new = both.world.there().join("app/new.txt");
    assert_eq!(std::fs::read_to_string(new).unwrap(), "later\n");
}

#[tokio::test]
async fn spec_chatmove_002_a_later_trip_goes_on_in_the_same_project() {
    let both = Both::new().await;
    both.goes().await;
    both.comes_back().await;
    *both.mac.cards.lock().unwrap() = Some(card("another-model"));
    both.goes().await;
    both.comes_back().await;
    let far = &both.world.cloud.far;
    let made = far.asked("projects.create");
    assert_eq!(made.len(), 1);
    let root = json!({ "gateway": "the-mac", "project": "default", "session": THREAD });
    assert_eq!(made[0]["twinOf"], root);
    let gone = AwayError::Refused("copy_not_now".into());
    far.refuses
        .lock()
        .unwrap()
        .insert("sessionCopies.add", gone);
    both.moves.leave(THREAD, THEIRS, "owner").await.unwrap();
    assert!(both.moves.go_on(THREAD).await.is_err());
    assert_eq!(both.work().0, Work::Home);
    both.goes().await;
    assert_eq!(far.asked("projects.create").len(), 2);
}

#[tokio::test]
async fn spec_chatmove_002_a_chat_that_can_not_come_back_goes_on_there() {
    let both = Both::new().await;
    both.goes().await;
    both.says(true, "nobody saw this").await;
    both.says(false, "second").await;
    both.moves.come_home(THREAD, "owner").await.unwrap();
    let stays = both.moves.go_on(THREAD).await.unwrap();
    assert_eq!(both.work().0, Work::There);
    assert!(stays.told.unwrap().contains("stays there"));
    assert_eq!(both.runs().await, (false, true));
}

#[tokio::test]
async fn spec_chatmove_011_a_step_that_could_not_be_noted_is_still_taken() {
    let both = Both::new().await;
    both.moves.leave(THREAD, THEIRS, "owner").await.unwrap();
    *both.world.notes.1.lock().unwrap() = Some("chat_arrived");
    let went = both.moves.go_on(THREAD).await;
    assert!(matches!(went, Err(AwayError::Unrecorded(_))), "{went:?}");
    assert_eq!(both.work().0, Work::There);
    assert_eq!(both.noted("chat_arrived"), 0);
    *both.world.notes.1.lock().unwrap() = None;
    both.moves.go_on(THREAD).await.unwrap();
    assert_eq!(both.runs().await, (false, true));
    assert_eq!(both.noted("chat_arrived"), 1);
}

#[tokio::test]
async fn spec_chatmove_011_a_step_that_could_not_be_noted_is_noted_once_it_can_be() {
    let both = Both::new().await;
    both.goes().await;
    both.comes_back().await;
    let mut record = both.moves.read(THREAD).unwrap().unwrap();
    let event = both.world.notes.0.lock().unwrap().last().unwrap().clone();
    record.untold.push(event.clone());
    ChatRecords::save(both.records.as_ref(), &record).unwrap();
    both.moves.look().await;
    assert_eq!(both.moves.read(THREAD).unwrap().unwrap().untold, []);
    let notes = both.world.notes.0.lock().unwrap();
    assert_eq!(notes.iter().filter(|note| **note == event).count(), 2);
}

#[tokio::test]
async fn spec_keptjob_005_a_crash_on_one_copy_is_over_at_the_next_look() {
    let both = Both::new().await;
    both.goes().await;
    let (side, copies) = (&both.there.side, &both.there.area.copies);
    side.deleted.store(true, Ordering::SeqCst);
    side.crashes.store(1, Ordering::SeqCst);
    copies.forget_deleted().await;
    assert!(both.there.records.read(THREAD).unwrap().is_some());
    copies.forget_deleted().await;
    assert_eq!(both.there.records.read(THREAD).unwrap(), None);
}

#[tokio::test]
async fn spec_chatmove_011_a_box_notes_a_step_once_it_can() {
    for action in ["copy_held", "copy_opened"] {
        let both = Both::new().await;
        both.moves.leave(THREAD, THEIRS, "owner").await.unwrap();
        *both.world.notes.1.lock().unwrap() = Some(action);
        both.moves.go_on(THREAD).await.unwrap_err();
        assert_eq!(both.noted(action), 0);
        *both.world.notes.1.lock().unwrap() = None;
        both.moves.go_on(THREAD).await.unwrap();
        both.there.area.copies.forget_deleted().await;
        assert_eq!(both.noted(action), 1);
        assert_eq!(both.runs().await, (false, true));
    }
}

#[tokio::test]
async fn spec_chatmove_011_a_close_that_was_not_noted_is_noted_as_done() {
    let both = Both::new().await;
    both.goes().await;
    both.moves.come_home(THREAD, "owner").await.unwrap();
    *both.world.notes.1.lock().unwrap() = Some("copy_closed");
    let _ = both.moves.go_on(THREAD).await;
    *both.world.notes.1.lock().unwrap() = None;
    both.moves.go_on(THREAD).await.unwrap();
    both.there.area.copies.forget_deleted().await;
    let notes = both.world.notes.0.lock().unwrap();
    let closed: Vec<_> = notes
        .iter()
        .filter(|note| note.action == "copy_closed")
        .map(|note| note.failure.as_deref())
        .collect();
    assert_eq!(closed, [None]);
}

#[tokio::test]
async fn spec_chatmove_011_the_end_of_a_copy_keeps_its_time_until_it_is_noted() {
    let both = Both::new().await;
    both.goes().await;
    *both.world.notes.1.lock().unwrap() = Some("copy_forgotten");
    let me = signed_in("owner");
    let chat = json!({ "requestId": "ask", "sessionId": THREAD });
    let gone = both.there.asked(&me, "sessionCopies.delete", chat).await;
    assert!(gone.is_err());
    let copies = &both.there.area.copies;
    copies.forget_deleted().await;
    let ended = both.there.records.read(THREAD).unwrap().unwrap().untold;
    *both.world.notes.1.lock().unwrap() = None;
    copies.forget_deleted().await;
    copies.forget_deleted().await;
    assert_eq!(both.there.records.read(THREAD).unwrap(), None);
    let notes = both.world.notes.0.lock().unwrap();
    let told: Vec<_> = notes
        .iter()
        .filter(|note| note.action == "copy_forgotten")
        .cloned()
        .collect();
    assert_eq!(told, ended);
    assert_eq!(told.len(), 1);
}

#[tokio::test]
async fn a_box_that_can_not_tell_its_agents_still_gives_the_chat_back() {
    let both = Both::new().await;
    *both.there.side.agents.lock().unwrap() = None;
    let left = both.moves.leave(THREAD, THEIRS, "owner").await.unwrap_err();
    assert!(left.to_string().contains("can't tell"), "{left}");
    *both.there.side.agents.lock().unwrap() = Some(vec!["claude".into()]);
    both.goes().await;
    *both.there.side.agents.lock().unwrap() = None;
    both.comes_back().await;
}

#[tokio::test]
async fn spec_chatmove_010_a_copy_on_its_way_is_only_for_who_sent_it() {
    let both = Both::new().await;
    both.moves.leave(THREAD, THEIRS, "owner").await.unwrap();
    let damaged = both.world.cloud.root.join(THEIRS).join("nessa-chats");
    std::fs::create_dir_all(damaged.join(format!("{THREAD}-1"))).unwrap();
    let order = json!({
        "requestId": "ask", "sessionId": THREAD, "trip": 1, "projectId": "far-channel00",
        "card": { "agent": "claude", "model": "m", "approvalMode": "ask" },
    });
    let me = signed_in("owner");
    let began = both
        .there
        .asked(&me, "sessionCopies.add", order.clone())
        .await;
    assert_eq!(began.unwrap_err().1, "copy_unfit");
    let other = signed_in("somebody-else");
    let taken = both.there.asked(&other, "sessionCopies.add", order).await;
    assert_eq!(taken.unwrap_err().1, "copy_not_now");
    let chat = json!({ "requestId": "ask", "sessionId": THREAD });
    for other in [other, owner(person("owner", "another-org"))] {
        let taken = both
            .there
            .asked(&other, "sessionCopies.delete", chat.clone());
        assert_eq!(taken.await.unwrap_err().1, "copy_not_now");
    }
    both.there
        .asked(&me, "sessionCopies.delete", chat)
        .await
        .unwrap();
}

#[tokio::test]
async fn one_chat_that_can_not_be_read_leaves_the_list_incomplete() {
    let both = Both::new().await;
    both.goes().await;
    both.mac.unseen.store(true, Ordering::SeqCst);
    let area = ChatPlacesArea {
        moves: both.moves.clone(),
        folders: both.no_folders(),
    };
    let list = ask::<SessionPlacesList>(&area, &signed_in("owner"), json!({})).await;
    assert_eq!(list, Ok(json!({ "items": [], "complete": false })));
}

#[tokio::test]
async fn spec_chatmove_003_a_chat_the_box_was_not_told_to_open_opens_later() {
    let both = Both::new().await;
    let area = ChatPlacesArea {
        moves: both.moves.clone(),
        folders: both.no_folders(),
    };
    let far = &both.world.cloud.far;
    let lost = AwayError::Lost("no answer".into());
    far.refuses
        .lock()
        .unwrap()
        .insert("sessionCopies.open", lost);
    both.moves.leave(THREAD, THEIRS, "owner").await.unwrap();
    assert!(both.moves.go_on(THREAD).await.is_err());
    assert_eq!(both.work().0, Work::There);
    let list = || async {
        let list = ask::<SessionPlacesList>(&area, &signed_in("owner"), json!({})).await;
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
    let stays = both.moves.go_on(THREAD).await.unwrap();
    assert_eq!(both.work().0, Work::There);
    assert_eq!(stays.told, Some(AwayError::AtWork.to_string()));
    assert_eq!(both.runs().await, (false, true));
    *both.there.side.at_work.lock().unwrap() = false;
    both.comes_back().await;
}

#[tokio::test]
async fn spec_chatmove_006_what_a_box_lacks_is_named_before_the_chat_leaves() {
    let both = Both::new().await;
    both.there
        .side
        .agents
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .clear();
    let left = both.moves.leave(THREAD, THEIRS, "owner").await.unwrap_err();
    assert!(left.to_string().contains("claude"), "{left}");
    let older = AwayError::Refused("invalid_request".into());
    let refuses = &both.world.cloud.far.refuses;
    refuses.lock().unwrap().insert("sessionCopies.get", older);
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
    let went = both.moves.go_on(THREAD).await;
    assert!(matches!(went, Err(AwayError::History(_))), "{went:?}");
    assert_eq!(both.runs().await, (true, false));
    assert_eq!(both.said(true).await, ["first", "third"]);
}

#[tokio::test]
async fn spec_chatmove_013_a_move_can_be_called_off_until_the_chat_is_there() {
    let both = Both::new().await;
    both.moves.leave(THREAD, THEIRS, "owner").await.unwrap();
    let far = &both.world.cloud.far;
    far.loses.lock().unwrap().push("sessionCopies.add");
    assert!(both.moves.go_on(THREAD).await.is_err());
    let back = both.moves.come_home(THREAD, "owner").await.unwrap();
    assert!(back.may_run_here());
    both.goes().await;
    both.comes_back().await;
}

#[tokio::test]
async fn a_move_is_called_off_while_a_step_of_it_runs() {
    let both = Both::new().await;
    both.moves.leave(THREAD, THEIRS, "owner").await.unwrap();
    let (reached, release) = both.world.cloud.far.holds("sessionCopies.add");
    let going = {
        let moves = both.moves.clone();
        tokio::spawn(async move { moves.go_on(THREAD).await })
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
    let went = both.moves.go_on(THREAD).await;
    assert!(matches!(went, Err(AwayError::Refused(_))), "{went:?}");
    assert_eq!(both.runs().await, (true, false));
    let kept = both.there.area.copies.state(THREAD).await.unwrap();
    assert_eq!(kept.stands, shapes::SessionCopyStands::None);
}

#[tokio::test]
async fn spec_chatmove_011_each_step_is_recorded_also_when_it_fails() {
    let both = Both::new().await;
    both.moves.leave(THREAD, THEIRS, "owner").await.unwrap();
    let far = &both.world.cloud.far;
    far.loses.lock().unwrap().push("sessionCopies.add");
    assert!(both.moves.go_on(THREAD).await.is_err());
    both.moves.go_on(THREAD).await.unwrap();
    both.comes_back().await;
    let notes = both.world.notes.0.lock().unwrap();
    let about: Vec<_> = notes
        .iter()
        .filter(|note| note.action.starts_with("chat_") || note.action.starts_with("copy_"))
        .map(|note| (note.action.as_ref(), note.failure.as_deref()))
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
        folders: both.no_folders(),
    };
    let me = signed_in("owner");
    let nowhere = ask::<SessionPlacesList>(&area, &me, json!({})).await;
    assert_eq!(nowhere, Ok(json!({ "items": [], "complete": true })));
    let gone = ask::<SessionPlacesMove>(&area, &me, asks(Some(THEIRS))).await;
    let going = json!({
        "sessionId": THREAD,
        "work": "going",
        "boxId": THEIRS,
        "trouble": null,
        "told": null,
        "folderAsk": null,
    });
    assert_eq!(gone, Ok(json!({ "place": going, "stays": null })));
    let again = ask::<SessionPlacesMove>(&area, &me, asks(Some(THEIRS))).await;
    assert_eq!(again, gone);
    both.moves.go_on(THREAD).await.unwrap();
    let there = ask::<SessionPlacesList>(&area, &me, json!({}))
        .await
        .unwrap();
    assert_eq!(there["items"][0]["work"], "there");
    let back = ask::<SessionPlacesMove>(&area, &me, asks(None))
        .await
        .unwrap();
    assert_eq!(back["place"]["work"], "returning");
    both.moves.go_on(THREAD).await.unwrap();
    let here = ask::<SessionPlacesList>(&area, &me, json!({}))
        .await
        .unwrap();
    assert_eq!(here["items"][0]["work"], "here");
    assert_eq!(here["items"][0]["boxId"], Value::Null);
}

#[tokio::test]
async fn a_chat_that_stays_says_why_and_nothing_was_changed() {
    let both = Both::new().await;
    let area = ChatPlacesArea {
        moves: both.moves.clone(),
        folders: both.no_folders(),
    };
    *both.mac.at_work.lock().unwrap() = true;
    let stays = ask::<SessionPlacesMove>(&area, &signed_in("owner"), asks(Some(THEIRS))).await;
    let why = AwayError::AtWork.to_string();
    assert_eq!(stays, Ok(json!({ "place": null, "stays": why })));
    assert!(both.moves.read(THREAD).unwrap().is_none());
}

#[tokio::test]
async fn spec_chatmove_010_only_the_owner_moves_a_chat() {
    let both = Both::new().await;
    let area = ChatPlacesArea {
        moves: both.moves.clone(),
        folders: both.no_folders(),
    };
    let other = signed_in("somebody-else");
    let asked = ask::<SessionPlacesMove>(&area, &other, asks(Some(THEIRS))).await;
    assert_eq!(asked, Err((Happened::Nothing, "session_not_found", None)));
    assert!(both.moves.read(THREAD).unwrap().is_none());
    both.goes().await;
    let seen = ask::<SessionPlacesList>(&area, &other, json!({})).await;
    assert_eq!(seen, Ok(json!({ "items": [], "complete": true })));
    let order = json!({ "requestId": "ask", "sessionId": THREAD, "trip": 1 });
    for method in [
        "sessionCopies.open",
        "sessionCopies.close",
        "sessionCopies.pack",
    ] {
        let asked = both.there.asked(&other, method, order.clone()).await;
        assert_eq!(asked, Err((Happened::Nothing, "copy_not_now", None)));
    }
    let chat = json!({ "sessionId": THREAD });
    let seen = both.there.asked(&other, "sessionCopies.get", chat).await;
    assert_eq!(seen.unwrap()["stands"], "none");
    assert_eq!(both.runs().await, (false, true));
}

#[tokio::test]
async fn spec_chatmove_012_the_history_here_is_kept_until_the_delete_is_done() {
    let both = Both::new().await;
    both.goes().await;
    both.mac.erases.store(true, Ordering::SeqCst);
    both.is_deleted().await;
    both.moves.look().await;
    assert_eq!(both.there.stands().await, shapes::SessionCopyStands::None);
    assert!(!is_erased(&both.storage).await);
    assert!(both.kept().unwrap().boxes.is_empty());
    both.mac.erases.store(false, Ordering::SeqCst);
    both.moves.look().await;
    assert!(is_erased(&both.storage).await);
    assert_eq!(both.kept(), None);
}

#[tokio::test]
async fn spec_chatmove_012_a_delete_does_not_wait_as_long_as_a_failed_move() {
    let both = Both::new().await;
    both.goes().await;
    let mut record = both.record();
    record.waits_until_ms = u64::MAX;
    ChatRecords::save(both.records.as_ref(), &record).unwrap();
    both.moves.look().await;
    assert!(both.kept().is_some());
    both.is_deleted().await;
    both.moves.look().await;
    assert_eq!(both.kept(), None);
}

#[tokio::test]
async fn spec_chatmove_013_a_move_called_off_needs_nothing_from_the_files_there() {
    let both = Both::new().await;
    both.moves.leave(THREAD, THEIRS, "owner").await.unwrap();
    let far = &both.world.cloud.far;
    far.loses.lock().unwrap().push("sessionCopies.add");
    assert!(both.moves.go_on(THREAD).await.is_err());
    let files = || both.world.records().read(THREAD).unwrap().unwrap().away;
    assert_eq!(files().work(), Work::There);
    let changed = both.world.home().join("app/a.txt");
    std::fs::write(&changed, "changed here meanwhile\n").unwrap();
    let back = both.moves.come_home(THREAD, "owner").await.unwrap();
    assert!(back.may_run_here());
    assert_eq!(files().work(), Work::Home);
    let kept = std::fs::read_to_string(&changed).unwrap();
    assert_eq!(kept, "changed here meanwhile\n");

    both.goes().await;
    let there = both.world.records().read(THREAD).unwrap().unwrap();
    let there = both.world.cloud.root.join(THEIRS).join(there.far_root());
    let there = std::fs::read_to_string(there.join("app/a.txt")).unwrap();
    assert_eq!(there, "changed here meanwhile\n");
}

#[tokio::test]
async fn spec_chatmove_002_files_that_can_not_come_back_leave_the_chat_there() {
    let both = Both::new().await;
    both.goes().await;
    let there = both.world.there();
    std::fs::write(there.join("app/a.txt"), "made there\n").unwrap();
    let here = both.world.home().join("app/a.txt");
    std::fs::write(&here, "changed here\n").unwrap();
    both.moves.come_home(THREAD, "owner").await.unwrap();
    both.moves.go_on(THREAD).await.unwrap();
    assert_eq!(both.work().0, Work::There);
    let files = both.world.records().read(THREAD).unwrap().unwrap();
    assert_eq!(files.away.work(), Work::There);
    assert_eq!(both.runs().await, (false, true));

    std::fs::write(&here, "one\n").unwrap();
    both.comes_back().await;
    assert_eq!(std::fs::read_to_string(&here).unwrap(), "made there\n");
}

#[tokio::test]
async fn one_long_move_does_not_hold_up_a_delete() {
    let both = Both::new().await;
    let (reached, release) = both.world.cloud.far.holds("sessionCopies.add");
    let looking = {
        let copies = both.there.area.copies.clone();
        tokio::spawn(both.moves.clone().keep_looking(copies))
    };
    both.moves.leave(THREAD, THEIRS, "owner").await.unwrap();
    reached.notified().await;
    both.is_deleted().await;
    tokio::time::timeout(Duration::from_secs(10), async {
        while both.kept().is_some() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    looking.abort();
    drop(release);
}
