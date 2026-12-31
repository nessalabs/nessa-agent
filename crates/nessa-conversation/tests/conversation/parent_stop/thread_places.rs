use super::*;
use crate::application::{
    service::projects_in_memory::{FoldersMadeIn, ProjectsInMemory},
    Base, ChannelsWiring,
};
use crate::domain::{
    BranchWords, Channel, ChannelDefaults, ChannelName, ChannelNotes, ChannelRequest,
    ChannelResources,
};
use nessa_session_view::domain::ConversationModelId;
use std::collections::HashMap;

struct OwnFolders {
    under: PathBuf,
    asked: Mutex<Vec<AskForBase>>,
    made: Mutex<HashMap<ConversationId, PathBuf>>,
    has_open_work: AtomicBool,
    added: Mutex<Vec<ConversationId>>,
    meanwhile: Mutex<Option<EnvironmentFuture<'static, ()>>>,
}

impl WorkingCopies for OwnFolders {
    fn set_back_before(
        &self,
        _: &AskToSetBack,
    ) -> Result<Option<DatabaseOutcome>, ConversationError> {
        Ok(None)
    }
    fn start(&self, ask: AskForBase) -> EnvironmentFuture<'_, Result<(), BaseRefused>> {
        if ask.base.is_some() && !self.has_open_work.load(Ordering::SeqCst) {
            let folder = self.under.join(ask.chat.to_string());
            std::fs::create_dir_all(&folder).unwrap();
            self.made.lock().unwrap().insert(ask.chat.clone(), folder);
        }
        if ask.base.is_none() {
            self.made.lock().unwrap().remove(&ask.chat);
        }
        self.asked.lock().unwrap().push(ask);
        let meanwhile = self.meanwhile.lock().unwrap().take();
        Box::pin(async {
            if let Some(meanwhile) = meanwhile {
                meanwhile.await;
            }
            Ok(())
        })
    }
    fn keeps(&self, chat: &ConversationId) -> Result<bool, ConversationError> {
        Ok(self.folder(chat)?.is_some())
    }
    fn folder(&self, chat: &ConversationId) -> Result<Option<PathBuf>, ConversationError> {
        Ok(self.made.lock().unwrap().get(chat).cloned())
    }
    fn start_of_work(
        &self,
        _: ConversationId,
    ) -> EnvironmentFuture<'_, Result<Option<WorkStart>, ConversationError>> {
        Box::pin(async { Ok(None) })
    }
    fn work(
        &self,
        chat: ConversationId,
    ) -> EnvironmentFuture<'_, Result<Option<WorkInCopy>, ConversationError>> {
        let has_one = self.made.lock().unwrap().contains_key(&chat);
        Box::pin(async move { Ok(has_one.then(new_work)) })
    }
    fn change_work(
        &self,
        ask: AskForWork,
    ) -> EnvironmentFuture<'_, Result<WorkCarried, ConversationError>> {
        self.added.lock().unwrap().push(ask.chat);
        Box::pin(async { Ok(WorkCarried::Is(WorkOutcome::Done)) })
    }
    fn asked_to_combine(&self, _: &ConversationId) -> Result<Option<AskedTurn>, ConversationError> {
        Ok(None)
    }
    fn person_wrote(
        &self,
        _: ConversationId,
        _: AskedTurn,
    ) -> EnvironmentFuture<'_, Result<(), ConversationError>> {
        Box::pin(async { Ok(()) })
    }
    fn add_combined(
        &self,
        _: ConversationId,
        _: String,
    ) -> EnvironmentFuture<'_, Result<WorkOutcome, ConversationError>> {
        Box::pin(async { Ok(WorkOutcome::NothingNew) })
    }
}

struct Project {
    service: ConversationService,
    provider: Arc<ProviderFactory>,
    copies: Arc<OwnFolders>,
    storage: Arc<RecordStorage>,
    metadata: Arc<LocalConversationStore>,
    channel: Channel,
    coordinator: ConversationId,
    _directory: tempfile::TempDir,
}

impl Project {
    async fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("data");
        let provider = Arc::new(ProviderFactory::default());
        let copies = Arc::new(OwnFolders {
            under: directory.path().join("own"),
            asked: Mutex::default(),
            made: Mutex::default(),
            has_open_work: AtomicBool::new(false),
            added: Mutex::default(),
            meanwhile: Mutex::default(),
        });
        let agents = only(Arc::new(Provider::new(provider.clone())));
        let (ownership, _built) = ownership_wiring(&root, true, 32, None);
        let channels = ChannelsWiring {
            store: Arc::<ProjectsInMemory>::default(),
            folders: Arc::new(FoldersMadeIn(directory.path().join("project"))),
        };
        let (service, storage, metadata) = fixture_in_with_agents_and_wiring(
            &root,
            ConversationAgents::from_source(
                [AgentId::CLAUDE].into(),
                AgentId::CLAUDE,
                Arc::new(AnyFolder(agents)),
            )
            .unwrap(),
            Environments::new(in_process_environment(), Arc::new(FilePlaces::new(&root)))
                .with_working_copies(copies.clone()),
            |_, _| crate::application::ConversationWiring {
                ownership: Some(ownership),
                channels: Some(channels),
                settings_audit: Some(Arc::<RecordingSettingsAudit>::default()),
                ..Default::default()
            },
        );
        recover_owned(&service, &root).await;
        let wanted = ChannelRequest {
            name: ChannelName::new("Shop").unwrap(),
            folder: None,
            defaults: ChannelDefaults {
                agent: AgentId::CLAUDE,
                model: ConversationModelId::new("default").unwrap(),
                mode: ConversationApprovalMode::Ask,
            },
            notes: ChannelNotes::default(),
            resources: ChannelResources::default(),
            coordinator_on: true,
            twin_of: None,
            made_for: None,
        };
        let channel = service
            .create_channel(
                caller("project"),
                caller("project").owner(),
                "project".into(),
                wanted,
            )
            .await
            .unwrap();
        let coordinator = channel.coordinator_id();
        let project = Self {
            service,
            provider,
            copies,
            storage,
            metadata,
            channel,
            coordinator: coordinator.clone(),
            _directory: directory,
        };
        project.opens(&coordinator, Some(&project.channel)).await;
        project
    }

    async fn opens(&self, chat: &ConversationId, project: Option<&Channel>) {
        let requested = RequestedConversation {
            channel: project.map(|project| project.id().clone()),
            ..RequestedConversation::default()
        };
        let request = format!("open-{chat}");
        self.service
            .create(chat.clone(), caller(&request), requested)
            .await
            .unwrap();
    }

    async fn starts(&self, starter: &ConversationId, about: &str) -> ConversationId {
        let thread = id();
        let turn = format!("turn-{thread}");
        let work = hold_turn(&self.service, &self.provider, starter, &turn).await;
        let requested = RequestedConversation {
            about: BranchWords::of(about),
            ..RequestedConversation::default()
        };
        let from = source(starter, &turn, &format!("start-{thread}"));
        self.service
            .create_owned_thread(from, thread.clone(), requested)
            .await
            .unwrap();
        work.send(()).unwrap();
        thread
    }

    async fn works_in(&self, chat: &ConversationId) -> PathBuf {
        match self.service.conversation_folder(chat).await.unwrap() {
            ConversationFolder::Folder(folder) => folder,
            other => panic!("{other:?}"),
        }
    }

    fn own(&self, chat: &ConversationId) -> PathBuf {
        self.copies.under.join(chat.to_string())
    }

    fn asked_last(&self) -> AskForBase {
        self.copies.asked.lock().unwrap().last().cloned().unwrap()
    }

    async fn end(self) {
        retire(self.service, self.storage, self.metadata).await;
    }
}

#[tokio::test]
async fn spec_threadbranch_001_a_thread_of_the_coordinator() {
    let project = Project::new().await;
    let folder = project.works_in(&project.coordinator).await;
    let asked = project.copies.asked.lock().unwrap().len();
    let thread = project.starts(&project.coordinator, "Fix the login").await;
    assert_eq!(project.copies.asked.lock().unwrap().len(), asked + 1);
    assert_eq!(
        project.asked_last(),
        AskForBase {
            chat: thread.clone(),
            folder: Some(folder.clone()),
            base: Some(Base::ByItself),
            about: BranchWords::of("fix the login"),
            initiator: "person".into(),
        }
    );
    assert_eq!(project.works_in(&thread).await, project.own(&thread));
    assert_eq!(project.works_in(&project.coordinator).await, folder);
    project.end().await;
}

#[tokio::test]
async fn spec_threadbranch_001_a_thread_of_a_thread() {
    let project = Project::new().await;
    let thread = project.starts(&project.coordinator, "one").await;
    let below = project.starts(&thread, "two").await;
    assert_eq!(project.asked_last().folder, Some(project.own(&thread)));
    assert_eq!(project.works_in(&below).await, project.own(&below));
    project.end().await;
}

#[tokio::test]
async fn spec_threadbranch_001_open_work_keeps_the_folder() {
    let project = Project::new().await;
    let thread = project.starts(&project.coordinator, "one").await;
    project.copies.has_open_work.store(true, Ordering::SeqCst);
    let asked = project.copies.asked.lock().unwrap().len();
    let below = project.starts(&thread, "two").await;
    assert_eq!(project.copies.asked.lock().unwrap().len(), asked + 1);
    assert_eq!(project.asked_last().chat, below);
    assert_eq!(project.works_in(&below).await, project.own(&thread));
    project.end().await;
}

#[tokio::test]
async fn spec_threadbranch_001_a_refused_thread_keeps_no_worktree() {
    let project = Project::new().await;
    project.provider.turn_cancel.store(true, Ordering::SeqCst);
    let starter = &project.coordinator;
    let work = hold_turn(&project.service, &project.provider, starter, "turn").await;
    let start = |thread: &ConversationId, turn: &str| {
        let from = source(starter, turn, &format!("start-{thread}"));
        let requested = RequestedConversation::default();
        let (service, thread) = (project.service.clone(), thread.clone());
        async move { service.create_owned_thread(from, thread, requested).await }
    };
    let asked = project.copies.asked.lock().unwrap().len();
    assert!(start(&id(), "another-turn").await.is_err());
    assert_eq!(project.copies.asked.lock().unwrap().len(), asked);

    let thread = id();
    let held = Arc::new(AtomicBool::new(false));
    let stops = {
        let (service, starter) = (project.service.clone(), starter.clone());
        let (thread, held) = (thread.clone(), held.clone());
        async move {
            held.store(service.is_creating(&thread), Ordering::SeqCst);
            let storage = service.commands().unwrap();
            let by = caller("stop");
            let stopped = service.stop_command(storage, starter, by, "turn".into());
            stopped.await.unwrap();
        }
    };
    *project.copies.meanwhile.lock().unwrap() = Some(Box::pin(stops));
    assert!(start(&thread, "turn").await.is_err());
    assert!(held.load(Ordering::SeqCst) && !project.service.is_creating(&thread));
    assert_eq!(project.asked_last().chat, thread);
    assert_eq!(project.asked_last().base, None);
    assert!(!project.copies.keeps(&thread).unwrap());
    drop(work);
    project.end().await;
}

#[tokio::test]
async fn spec_threadbranch_001_an_agent_that_does_not_start() {
    let project = Project::new().await;
    let starter = &project.coordinator;
    let work = hold_turn(&project.service, &project.provider, starter, "turn").await;
    *project.provider.open_failure.lock().unwrap() = Some(AgentError::Closed);
    let thread = id();
    let from = source(starter, "turn", "start");
    let requested = RequestedConversation::default();
    let asked = project
        .service
        .create_owned_thread(from, thread.clone(), requested);
    assert!(asked.await.is_err());
    assert_eq!(project.asked_last().chat, thread);
    assert_eq!(project.asked_last().base, Some(Base::ByItself));
    let kept = load_conversation(project.metadata.as_ref(), &thread).await;
    assert!(kept.unwrap().is_some());
    assert_eq!(project.works_in(&thread).await, project.own(&thread));
    let by = caller("again");
    let again = project
        .service
        .create(thread.clone(), by, RequestedConversation::default());
    assert!(again.await.map(drop).is_ok());
    work.send(()).unwrap();
    project.end().await;
}

#[tokio::test]
async fn spec_threadbranch_001_a_chat_in_no_project() {
    let project = Project::new().await;
    let chat = id();
    project.opens(&chat, None).await;
    let asked = project.copies.asked.lock().unwrap().len();
    project.starts(&chat, "one").await;
    assert_eq!(project.copies.asked.lock().unwrap().len(), asked);
    project.end().await;
}

#[tokio::test]
async fn spec_threadbranch_002_the_nearest_worktree() {
    let project = Project::new().await;
    let thread = project.starts(&project.coordinator, "one").await;
    project.copies.has_open_work.store(true, Ordering::SeqCst);
    let below = project.starts(&thread, "two").await;
    let lowest = project.starts(&below, "three").await;
    for chat in [&below, &lowest] {
        assert_eq!(project.works_in(chat).await, project.own(&thread));
        let by = caller("read");
        assert!(project.service.work(chat, &by).await.unwrap().is_some());
    }
    project.end().await;
}

#[tokio::test]
async fn spec_threadbranch_002_a_running_thread_elsewhere() {
    let project = Project::new().await;
    let one = project.starts(&project.coordinator, "one").await;
    let other = project.starts(&project.coordinator, "two").await;
    let work = hold_turn(&project.service, &project.provider, &other, "busy").await;
    let adds = |chat: &ConversationId| {
        let (service, chat) = (project.service.clone(), chat.clone());
        async move {
            service
                .change_work(chat, caller("add"), WorkChange::Add)
                .await
        }
    };
    let added = tokio::time::timeout(TURN_HOLD_HANG, async {
        loop {
            match adds(&one).await {
                Err(ConversationError::TurnRunning) => tokio::task::yield_now().await,
                added => return added,
            }
        }
    });
    assert_eq!(added.await.unwrap().unwrap(), WorkOutcome::Done);
    assert_eq!(*project.copies.added.lock().unwrap(), [one]);
    let refused = adds(&other).await;
    assert!(matches!(refused, Err(ConversationError::TurnRunning)));
    work.send(()).unwrap();
    project.end().await;
}

#[tokio::test]
async fn spec_threadbranch_002_nothing_runs_where_the_work_goes() {
    let project = Project::new().await;
    let thread = project.starts(&project.coordinator, "one").await;
    let below = project.starts(&thread, "two").await;
    let adds = |chat: &ConversationId| {
        let (service, chat) = (project.service.clone(), chat.clone());
        async move {
            service
                .change_work(chat, caller("add"), WorkChange::Add)
                .await
        }
    };
    let settled = |chat: ConversationId| {
        tokio::time::timeout(TURN_HOLD_HANG, async move {
            loop {
                match adds(&chat).await {
                    Err(ConversationError::TurnRunning) => tokio::task::yield_now().await,
                    added => return added,
                }
            }
        })
    };
    assert_eq!(
        settled(below.clone()).await.unwrap().unwrap(),
        WorkOutcome::Done
    );
    assert_eq!(
        settled(thread.clone()).await.unwrap().unwrap(),
        WorkOutcome::Done
    );

    let work = hold_turn(&project.service, &project.provider, &thread, "busy").await;
    let refused = adds(&below).await;
    assert!(matches!(refused, Err(ConversationError::TurnRunning)));
    work.send(()).unwrap();
    assert_eq!(
        settled(below.clone()).await.unwrap().unwrap(),
        WorkOutcome::Done
    );

    let work = hold_turn(
        &project.service,
        &project.provider,
        &project.coordinator,
        "busy",
    )
    .await;
    let refused = adds(&thread).await;
    assert!(matches!(refused, Err(ConversationError::TurnRunning)));
    assert_eq!(
        settled(below.clone()).await.unwrap().unwrap(),
        WorkOutcome::Done
    );
    work.send(()).unwrap();
    project.end().await;
}

#[tokio::test]
async fn spec_threadbranch_003_turned_off() {
    let project = Project::new().await;
    let folder = project.works_in(&project.coordinator).await;
    let there = project.starts(&project.coordinator, "one").await;
    project
        .service
        .set_channel_switch(
            &caller("off"),
            project.channel.id(),
            crate::domain::ChannelSwitch::OwnBranches,
            false,
        )
        .await
        .unwrap();
    let shares = project.starts(&project.coordinator, "two").await;
    assert_eq!(project.works_in(&shares).await, folder);
    assert_eq!(project.works_in(&there).await, project.own(&there));
    project.end().await;
}

#[tokio::test]
async fn spec_threadbranch_004_what_the_agents_are_told() {
    const MERGE: &str = "merge the branch it names in its report";
    const REPORT: &str = "name the branch when you report";
    let project = Project::new().await;
    let told = |chat: &ConversationId| {
        let (service, chat) = (project.service.clone(), chat.clone());
        async move {
            service
                .agent_place(&chat)
                .await
                .unwrap()
                .unwrap()
                .instructions
        }
    };
    let thread = project.starts(&project.coordinator, "one").await;
    let main = told(&project.coordinator).await;
    assert!(main.contains(MERGE) && !main.contains(REPORT));
    let below = told(&thread).await;
    assert!(below.contains(MERGE) && below.contains(REPORT));
    assert!(below.contains(project.own(&thread).to_str().unwrap()));
    project
        .service
        .set_channel_switch(
            &caller("off"),
            project.channel.id(),
            crate::domain::ChannelSwitch::OwnBranches,
            false,
        )
        .await
        .unwrap();
    assert!(!told(&project.coordinator).await.contains(MERGE));
    let shares = project.starts(&project.coordinator, "two").await;
    assert!(!told(&shares).await.contains(REPORT));
    project.end().await;
}
