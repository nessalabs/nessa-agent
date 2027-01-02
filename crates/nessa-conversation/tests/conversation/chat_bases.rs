use super::*;
use crate::application::service::projects_in_memory::{FoldersMadeIn, ProjectsInMemory};
use crate::application::{
    comes_before_the_work, error_code, AgentPlace, AskForBase, AskForWork, AskToSetBack, AskedTurn,
    Base, BaseRefused, ChannelsWiring, ConversationFolder, DatabaseOutcome, EnvironmentFuture,
    WorkCarried, WorkInCopy, WorkOutcome, WorkStart, WorkingCopies,
};
use crate::domain::{
    Channel, ChannelDefaults, ChannelName, ChannelNotes, ChannelRequest, ChannelResources,
};
use nessa_agent_ports::agent_execution::commands::CreationFailure;
use nessa_product_values::shapes::SessionErrorCode;
use std::sync::Mutex as StdMutex;

#[derive(Default)]
struct Copies {
    asked: StdMutex<Vec<AskForBase>>,
    refuses: StdMutex<Option<BaseRefused>>,
    holds: AtomicBool,
    half_made: AtomicBool,
    entered: Notify,
    goes_on: Notify,
}

const COPY: &str = "/own/copy";

impl WorkingCopies for Copies {
    fn set_back_before(
        &self,
        _: &AskToSetBack,
    ) -> Result<Option<DatabaseOutcome>, ConversationError> {
        Ok(None)
    }
    fn start(&self, ask: AskForBase) -> EnvironmentFuture<'_, Result<(), BaseRefused>> {
        Box::pin(async move {
            if let Some(why) = *self.refuses.lock().unwrap() {
                return Err(why);
            }
            self.asked.lock().unwrap().push(ask);
            if self.holds.load(Ordering::SeqCst) {
                self.entered.notify_one();
                self.goes_on.notified().await;
            }
            Ok(())
        })
    }

    fn keeps(&self, chat: &ConversationId) -> Result<bool, ConversationError> {
        Ok(self.half_made.load(Ordering::SeqCst) || self.folder(chat)?.is_some())
    }

    fn folder(&self, chat: &ConversationId) -> Result<Option<PathBuf>, ConversationError> {
        let asked = self.asked.lock().unwrap();
        let last = asked.iter().rfind(|ask| ask.chat == *chat);
        let base = last.and_then(|ask| ask.base.as_ref());
        Ok(base
            .filter(|base| matches!(base, Base::ByItself | Base::Branch { own_copy: true, .. }))
            .map(|_| COPY.into()))
    }

    fn start_of_work(
        &self,
        _: ConversationId,
    ) -> EnvironmentFuture<'_, Result<Option<WorkStart>, ConversationError>> {
        Box::pin(async { Ok(None) })
    }
    fn work(
        &self,
        _: ConversationId,
    ) -> EnvironmentFuture<'_, Result<Option<WorkInCopy>, ConversationError>> {
        Box::pin(async { Ok(None) })
    }

    fn change_work(
        &self,
        _: AskForWork,
    ) -> EnvironmentFuture<'_, Result<WorkCarried, ConversationError>> {
        Box::pin(async { Ok(WorkCarried::Is(WorkOutcome::NoWorktree)) })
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

struct Placing {
    agents: ConversationAgents,
    opened_in: Arc<StdMutex<Vec<PathBuf>>>,
}

impl ConversationAgentSource for Placing {
    fn resolve(&self, agent: AgentId) -> ConversationAgentFuture<'_> {
        Box::pin(async move { self.agents.resolve(agent).await.map(Some) })
    }

    fn resolve_for<'a>(
        &'a self,
        agent: AgentId,
        model: &'a str,
        mode: ConversationApprovalMode,
    ) -> ConversationAgentFuture<'a> {
        Box::pin(async move {
            let brief = Default::default();
            let resolved = self.agents.resolve_for(agent, model, mode, &brief);
            resolved.await.map(Some)
        })
    }

    fn resolve_in<'a>(
        &'a self,
        agent: AgentId,
        model: &'a str,
        mode: ConversationApprovalMode,
        place: &'a AgentPlace,
    ) -> ConversationAgentFuture<'a> {
        self.opened_in.lock().unwrap().push(place.folder.clone());
        self.resolve_for(agent, model, mode)
    }
}

fn from(branch: &str, own_copy: bool) -> RequestedConversation {
    RequestedConversation {
        base: Some(Base::Branch {
            branch: branch.into(),
            own_copy,
        }),
        ..Default::default()
    }
}

fn by_itself() -> RequestedConversation {
    RequestedConversation {
        base: Some(Base::ByItself),
        ..Default::default()
    }
}

struct Gateway {
    service: ConversationService,
    storage: Arc<RecordStorage>,
    metadata: Arc<LocalConversationStore>,
    copies: Arc<Copies>,
    opened_in: Arc<StdMutex<Vec<PathBuf>>>,
    _dir: tempfile::TempDir,
}

impl Gateway {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let copies = Arc::new(Copies::default());
        let here = here();
        let opened_in = Arc::<StdMutex<Vec<PathBuf>>>::default();
        let agents = only(Arc::new(Provider::new(
            Arc::new(ProviderFactory::default()),
        )));
        let channels = ChannelsWiring {
            store: Arc::<ProjectsInMemory>::default(),
            folders: Arc::new(FoldersMadeIn(dir.path().join("made"))),
        };
        let (service, storage, metadata) = fixture_wired(
            &dir.path().join("data"),
            ConversationAgents::from_source(
                [AgentId::CLAUDE].into(),
                AgentId::CLAUDE,
                Arc::new(Placing {
                    agents,
                    opened_in: opened_in.clone(),
                }),
            )
            .unwrap(),
            here.with_working_copies(copies.clone()),
            ConversationWiring {
                channels: Some(channels),
                ..Default::default()
            },
        );
        Self {
            service,
            storage,
            metadata,
            copies,
            opened_in,
            _dir: dir,
        }
    }

    async fn create(
        &self,
        id: &ConversationId,
        request: &str,
        wanted: RequestedConversation,
    ) -> Result<CreationReceipt, CreationFailure<ConversationError>> {
        self.service
            .create_command(self.storage.clone(), id.clone(), caller(request), wanted)
            .await
    }

    async fn end(self) {
        retire(self.service, self.storage, self.metadata).await;
    }
}

#[tokio::test]
async fn spec_chatbase_001_a_refused_base_makes_no_chat() {
    let gateway = Gateway::new();
    let chat = id();
    for (request, why) in [
        ("one", BaseRefused::NotARepository),
        ("two", BaseRefused::BranchNotFound),
        ("three", BaseRefused::FolderOnOtherBranch),
        ("four", BaseRefused::NotMade),
        ("left", BaseRefused::LeftBehind),
    ] {
        *gateway.copies.refuses.lock().unwrap() = Some(why);
        let refused = gateway.create(&chat, request, from("main", true)).await;
        let Err(CreationFailure::Target(ConversationError::BaseRefused(told))) = refused else {
            panic!("{refused:?}");
        };
        assert_eq!(told, why);
        let applied = comes_before_the_work(&ConversationError::BaseRefused(told));
        assert_eq!(applied, why != BaseRefused::LeftBehind);
        assert!(gateway.metadata.load(&chat).await.unwrap().is_none());
        let not_made = matches!(why, BaseRefused::NotMade | BaseRefused::LeftBehind);
        let code = error_code(&ConversationError::BaseRefused(why));
        assert_eq!(code == SessionErrorCode::OwnCopyNotMade, not_made);
    }
    *gateway.copies.refuses.lock().unwrap() = None;
    let made = gateway.create(&chat, "five", from("main", true)).await;
    assert_eq!(made.unwrap().stage(), CreationStage::Ready);
    gateway.end().await;
}

#[tokio::test]
async fn spec_chatbase_006_a_chat_works_in_its_own_copy() {
    let gateway = Gateway::new();
    let (own, shared) = (id(), id());
    let copy = gateway.create(&own, "own", from("main", true)).await;
    copy.unwrap();
    let folder = gateway.create(&shared, "shared", from("main", false)).await;
    folder.unwrap();
    let works_in = |chat: ConversationId| {
        let service = gateway.service.clone();
        async move { service.conversation_folder(&chat).await.unwrap() }
    };
    assert_eq!(
        works_in(own.clone()).await,
        ConversationFolder::Folder(COPY.into())
    );
    assert_ne!(
        works_in(shared.clone()).await,
        ConversationFolder::Folder(COPY.into())
    );
    assert_eq!(*gateway.opened_in.lock().unwrap(), [PathBuf::from(COPY)]);
    let again = gateway.create(&own, "again", from("later", true)).await;
    assert_eq!(again.unwrap().stage(), CreationStage::Ready);
    let asked = gateway.copies.asked.lock().unwrap().clone();
    let asked: Vec<_> = asked
        .iter()
        .map(|ask| (&ask.chat, ask.initiator.as_str()))
        .collect();
    assert_eq!(asked, [(&own, "person"), (&shared, "person")]);
    gateway.end().await;
}

#[tokio::test]
async fn spec_chatbase_004_a_chat_that_is_still_being_made() {
    let gateway = Gateway::new();
    let chat = id();
    assert!(!gateway.service.is_creating(&chat));
    gateway.copies.holds.store(true, Ordering::SeqCst);
    let making = gateway.create(&chat, "one", from("main", true));
    let looking = async {
        gateway.copies.entered.notified().await;
        assert!(gateway.metadata.load(&chat).await.unwrap().is_none());
        assert!(gateway.service.is_creating(&chat));
        gateway.copies.goes_on.notify_one();
    };
    let (made, ()) = tokio::join!(making, looking);
    made.unwrap();
    assert!(!gateway.service.is_creating(&chat));
    gateway.end().await;
}

#[tokio::test]
async fn spec_chatbase_006_a_copy_left_from_a_chat_that_was_not_made() {
    let gateway = Gateway::new();
    for (request, wanted) in [
        ("one", from("main", false)),
        ("two", RequestedConversation::default()),
    ] {
        let chat = id();
        let left = AskForBase {
            chat: chat.clone(),
            folder: None,
            base: from("main", true).base,
            about: None,
            initiator: "person".into(),
        };
        gateway.copies.start(left).await.unwrap();
        gateway.create(&chat, request, wanted).await.unwrap();
        assert_ne!(
            gateway.service.conversation_folder(&chat).await.unwrap(),
            ConversationFolder::Folder(COPY.into())
        );
    }
    gateway.copies.half_made.store(true, Ordering::SeqCst);
    let chat = id();
    let plain = RequestedConversation::default();
    gateway.create(&chat, "three", plain).await.unwrap();
    let last = gateway.copies.asked.lock().unwrap().pop().unwrap();
    assert_eq!((last.chat, last.base), (chat, None));
    gateway.end().await;
}

#[tokio::test]
async fn spec_chatbase_007_the_receipt_names_the_base() {
    let gateway = Gateway::new();
    let chat = id();
    gateway
        .create(&chat, "one", from("main", true))
        .await
        .unwrap();
    let look = |wanted| {
        gateway.service.lookup_creation(
            gateway.storage.clone(),
            chat.clone(),
            caller("one"),
            wanted,
        )
    };
    assert!(look(from("main", true)).await.unwrap().is_some());
    for other in [
        from("main", false),
        from("later", true),
        by_itself(),
        RequestedConversation::default(),
    ] {
        assert!(matches!(look(other).await, Err(CreationFailure::Conflict)));
    }
    gateway.end().await;
}

#[tokio::test]
async fn spec_chatbase_001_a_copy_and_a_base_do_not_mix() {
    let gateway = Gateway::new();
    let fork = RequestedConversation {
        fork: true,
        ..from("main", true)
    };
    let refused = gateway.create(&id(), "fork", fork).await;
    assert!(matches!(
        refused,
        Err(CreationFailure::Target(ConversationError::InvalidInput))
    ));
    assert!(gateway.copies.asked.lock().unwrap().is_empty());
    gateway.end().await;
}

async fn project(service: &ConversationService) -> Channel {
    service
        .create_channel(
            caller("project"),
            caller("project").owner(),
            "project".into(),
            ChannelRequest {
                name: ChannelName::new("site").unwrap(),
                folder: None,
                defaults: ChannelDefaults {
                    agent: AgentId::CLAUDE,
                    model: ConversationModelId::new("test").unwrap(),
                    mode: ConversationApprovalMode::Ask,
                },
                notes: ChannelNotes::new("").unwrap(),
                resources: ChannelResources::new(vec![]).unwrap(),
                coordinator_on: false,
                twin_of: None,
                made_for: None,
            },
        )
        .await
        .unwrap()
}

#[tokio::test]
async fn spec_chatbase_010_the_receipt_names_it() {
    let gateway = Gateway::new();
    let chat = id();
    let project = project(&gateway.service).await;
    let there = |wanted: RequestedConversation| RequestedConversation {
        channel: Some(project.id().clone()),
        ..wanted
    };
    gateway
        .create(&chat, "one", there(by_itself()))
        .await
        .unwrap();
    let asked = gateway.copies.asked.lock().unwrap().clone();
    assert_eq!(asked[0].base, Some(Base::ByItself));
    for (wanted, is_it) in [(there(by_itself()), true), (there(from("", true)), false)] {
        let found = gateway
            .service
            .lookup_creation(gateway.storage.clone(), chat.clone(), caller("one"), wanted)
            .await;
        assert_eq!(matches!(found, Ok(Some(_))), is_it);
    }
    gateway.end().await;
}

#[tokio::test]
async fn spec_chatbase_010_a_chat_in_no_project() {
    let gateway = Gateway::new();
    let made = gateway.create(&id(), "one", by_itself()).await;
    assert_eq!(made.unwrap().stage(), CreationStage::Ready);
    assert_eq!(gateway.copies.asked.lock().unwrap()[0].base, None);
    gateway.end().await;
}

#[tokio::test]
async fn spec_chatbase_010_a_projects_coordinator() {
    let gateway = Gateway::new();
    let project = project(&gateway.service).await;
    let wanted = RequestedConversation {
        channel: Some(project.id().clone()),
        ..by_itself()
    };
    let made = gateway
        .create(&project.coordinator_id(), "one", wanted)
        .await;
    assert_eq!(made.unwrap().stage(), CreationStage::Ready);
    assert_eq!(gateway.copies.asked.lock().unwrap()[0].base, None);
    gateway.end().await;
}

#[tokio::test]
async fn spec_chatbase_010_a_gateway_without_copies() {
    let dir = tempfile::tempdir().unwrap();
    let (service, storage, metadata) = fixture(
        &dir.path().join("data"),
        Arc::new(ProviderFactory::default()),
    );
    let create = |request: &'static str, wanted| {
        service.create_command(storage.clone(), id(), caller(request), wanted)
    };
    assert_eq!(
        create("one", by_itself()).await.unwrap().stage(),
        CreationStage::Ready
    );
    assert!(matches!(
        create("two", from("main", true)).await,
        Err(CreationFailure::Target(
            ConversationError::EnvironmentNotConfigured
        ))
    ));
    retire(service, storage, metadata).await;
}
