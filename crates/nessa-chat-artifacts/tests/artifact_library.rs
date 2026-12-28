use nessa_agent_domain::{
    agent_execution::{
        leases::{LeaseId, SandboxProfiles},
        sessions::ExecutionSessionId,
    },
    common::value_objects::MediaType,
};
use nessa_agent_ports::agent_execution::{
    permissions::ActionContext,
    sessions::{ArtifactId, ArtifactName, ArtifactSource, RuntimeMessageCommitClock},
};
use nessa_artifacts::application::ChatArtifacts as DeleteChatArtifacts;
use nessa_artifacts::{
    application::{
        ArtifactOwner, ArtifactStore, ArtifactWrite, VersionAsk, VersionDraft, WriteTarget,
    },
    infrastructure::{Faults, FaultyRecords, Gate, MemoryBytes, MemoryRecords, RecordsFault},
};
use nessa_auth_ports::application::group_admin::{GroupClosure, GroupClosureReader};
use nessa_auth_ports::application::ports::AccessError;
use nessa_auth_ports::application::resource_shares::{
    ShareRole, ShareRow, ShareRows, SharedResource,
};
use nessa_auth_ports::domain::{AppNamespace, GroupId, OrganizationId, Owner, PrincipalId};
use nessa_chat_artifacts::{
    ArtifactKind, ArtifactReach, ChatArtifacts, ChatCaller, ChatPortError, CommentAsk,
    CommentReader, LibraryAsk, LibraryCursor, LibraryPage, LibraryReach, LibrarySort, LIBRARY_APPS,
    LIBRARY_SCAN_BUDGET,
};
use nessa_conversation::application::{
    AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource, AgentPlace,
    ChannelFolders, ChannelsWiring, ConversationAccessPolicyEvaluator, ConversationAgent,
    ConversationAgentFuture, ConversationAgentSource, ConversationAgents, ConversationCaller,
    ConversationDependencies, ConversationError, ConversationFuture, ConversationLimits,
    ConversationListing, ConversationRepository, ConversationService, ConversationWiring,
    FolderRefusal, ProviderSessionEraser, ProviderSessionErasers, Reader, RequestedConversation,
    SubmissionMode, SubmittedMessage, APP_ARTIFACT_READS, OWNER_ARTIFACT_READ, SHARE_READ,
};
use nessa_conversation::domain::{ChannelId, ChannelPath, ProviderSessionErasure};
use nessa_conversation_core::ConversationId;
use nessa_conversation_stores::conversation_test_support::{
    artifact_store_wiring, AcceptingAudit, AcceptingCreationAudit, AcceptingDeletionAudit,
    AcceptingModeAudit, Provider, ProviderFactory, RecordingFileLinkAudit,
    RecordingTurnOriginAudit, TestClock, DELETION_BUDGETS,
};
use nessa_conversation_stores::infrastructure::{
    in_process_environment, CedarConversationAccessPolicy, LocalChannelStore,
    LocalConversationStore, CONVERSATION_POLICIES,
};
use nessa_session_store::RecordStorage;
use nessa_session_view::domain::ConversationApprovalMode;
use nessa_types::agents::AgentId;
use nessa_types::app_identity::ExtensionAppId;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::time::Duration;

#[path = "artifact_library/kept.rs"]
mod kept;
#[path = "artifact_library/places.rs"]
mod places;

const OWNER: &str = "person";
const READER: &str = "kai";
const MATE: &str = "bea";

fn team() -> GroupId {
    GroupId::new("team").unwrap()
}

struct Erased;

impl ProviderSessionEraser for Erased {
    fn erase(&self, _: ExecutionSessionId) -> ConversationFuture<'_, ProviderSessionErasure> {
        Box::pin(async { Ok(ProviderSessionErasure::Deleted) })
    }
    fn cleanup_outstanding(&self) -> bool {
        false
    }
}

struct Team(Arc<Shared>);

impl GroupClosureReader for Team {
    fn closure(&self, _: &OrganizationId, who: &PrincipalId) -> Result<GroupClosure, AccessError> {
        let member = who.as_str() == OWNER
            || (who.as_str() == MATE && !self.0.mate_left.load(Ordering::SeqCst));
        Ok(GroupClosure {
            revision: 1,
            groups: member.then(team).into_iter().collect(),
            stands_for: None,
        })
    }
}

struct Anywhere(std::path::PathBuf);

impl ChannelFolders for Anywhere {
    fn accept_folder(&self, chosen: &ChannelPath) -> Result<ChannelPath, FolderRefusal> {
        Ok(chosen.clone())
    }
    fn accept_resource(&self, path: &ChannelPath) -> Result<ChannelPath, FolderRefusal> {
        Ok(path.clone())
    }
    fn make(&self, id: &ChannelId) -> Result<ChannelPath, FolderRefusal> {
        let folder = self.0.join(id.as_str());
        std::fs::create_dir_all(&folder).map_err(|_| FolderRefusal::Refused)?;
        ChannelPath::new(folder).map_err(|_| FolderRefusal::Refused)
    }
    fn let_go(&self, _: &ChannelId) -> Result<(), FolderRefusal> {
        Ok(())
    }
}

struct InAnyFolder(Arc<Provider>);

impl InAnyFolder {
    fn agents() -> ConversationAgents {
        let provider = Provider::new(Arc::new(ProviderFactory::default()));
        ConversationAgents::from_source(
            [AgentId::CLAUDE].into(),
            AgentId::CLAUDE,
            Arc::new(Self(Arc::new(provider))),
        )
        .unwrap()
    }
}

impl ConversationAgentSource for InAnyFolder {
    fn resolve(&self, _: AgentId) -> ConversationAgentFuture<'_> {
        let agent = ConversationAgent {
            workspace: None,
            provider: self.0.clone(),
            execution_audit: Arc::new(AcceptingAudit),
            reserved_output_tokens: 4096,
            readiness: None,
            sandbox: SandboxProfiles::HARNESS_DEFAULT,
        };
        Box::pin(async move { Ok(Some(agent)) })
    }
    fn resolve_for<'a>(
        &'a self,
        agent: AgentId,
        _: &'a str,
        _: ConversationApprovalMode,
    ) -> ConversationAgentFuture<'a> {
        self.resolve(agent)
    }
    fn resolve_in<'a>(
        &'a self,
        agent: AgentId,
        _: &'a str,
        _: ConversationApprovalMode,
        _: &'a AgentPlace,
    ) -> ConversationAgentFuture<'a> {
        self.resolve(agent)
    }
}

#[derive(Default)]
struct Shared {
    no_library: Mutex<Option<(AccessDenial, Vec<Owner>)>>,
    with_reader: Mutex<Vec<(String, Option<u64>)>>,
    down: AtomicBool,
    mate_left: AtomicBool,
}

impl ShareRows for Shared {
    fn reaching(
        &self,
        _: &OrganizationId,
        resource: SharedResource<'_>,
    ) -> Result<Vec<ShareRow>, AccessError> {
        if self.down.load(Ordering::SeqCst) {
            return Err(AccessError::Unavailable);
        }
        Ok(self
            .with_reader
            .lock()
            .unwrap()
            .iter()
            .filter(|(id, _)| id.as_str() == resource.id)
            .map(|(_, ends_at_ms)| ShareRow {
                subject: nessa_auth_ports::domain::OwnerRef::Person(
                    PrincipalId::new(READER).unwrap(),
                ),
                role: ShareRole::Read,
                ends_at_ms: *ends_at_ms,
            })
            .collect())
    }
}

struct Library {
    service: ConversationService,
    artifacts: Arc<ChatArtifacts>,
    metadata: Arc<LocalConversationStore>,
    store: ArtifactStore,
    shared: Arc<Shared>,
    _directory: tempfile::TempDir,
}

fn artifact_id(short: &str) -> ArtifactId {
    ArtifactId::parse(&format!("{short:0<32}")).unwrap()
}

fn person(who: &str, action: &str) -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new(who).unwrap(),
        surface_id: "panel".into(),
        action_id: action.into(),
        person: None,
    }
}

fn chat_person(who: &str, action: &str) -> ChatCaller {
    ChatCaller::from(&person(who, action))
}

struct LibraryDenied {
    policy: CedarConversationAccessPolicy,
    shared: Arc<Shared>,
}

impl ConversationAccessPolicyEvaluator for LibraryDenied {
    fn evaluate(&self, ask: &AccessAsk<'_>) -> AccessDecision {
        match (
            self.shared.no_library.lock().unwrap().as_ref(),
            ask.resource,
        ) {
            (Some((denial, of)), AccessResource::Library { owner, .. })
                if ask.action == AccessAction::LibraryEdit && of.contains(owner) =>
            {
                AccessDecision::Deny(denial.clone())
            }
            _ => self.policy.evaluate(ask),
        }
    }
}

fn library(bound: bool) -> Library {
    let store = bound.then(|| {
        ArtifactStore::new(
            Arc::new(MemoryRecords::default()),
            Arc::new(MemoryBytes::default()),
        )
    });
    library_with_store(store)
}

fn library_with_store(bound_store: Option<ArtifactStore>) -> Library {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("gateway");
    nessa_local_storage::create_directory(&root).unwrap();
    let shared = Arc::new(Shared::default());
    let policy: Arc<dyn ConversationAccessPolicyEvaluator> = Arc::new(LibraryDenied {
        policy: CedarConversationAccessPolicy::new()
            .unwrap()
            .with_groups(Arc::new(Team(shared.clone())))
            .with_shares(shared.clone()),
        shared: shared.clone(),
    });
    let storage = Arc::new(RecordStorage::new(root.join("records")).unwrap());
    let metadata = Arc::new(
        LocalConversationStore::open(&root.join("metadata.sqlite3"))
            .unwrap()
            .with_access_policy(policy.clone()),
    );
    let mut erasers = ProviderSessionErasers::default();
    erasers.register(AgentId::CLAUDE, Arc::new(Erased));
    let (store, chat_parts, built_artifacts) = match bound_store {
        Some(store) => {
            let (chat_parts, built) = artifact_store_wiring(store.clone());
            (store, Some(chat_parts), Some(built))
        }
        None => (
            ArtifactStore::new(
                Arc::new(MemoryRecords::default()),
                Arc::new(MemoryBytes::default()),
            ),
            None,
            None,
        ),
    };
    let service = ConversationService::with_wiring(
        ConversationDependencies {
            input_files: None,
            access_policy: policy,
            agents: InAnyFolder::agents(),
            storage: storage.clone(),
            metadata: metadata.clone(),
            mode_audit: Arc::new(AcceptingModeAudit),
            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: metadata.clone(),
            listing: metadata.clone(),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: erasers,
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(RuntimeMessageCommitClock::new()),
            clock: Arc::new(TestClock),
            environment: in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
        ConversationWiring {
            channels: Some(ChannelsWiring {
                store: Arc::new(LocalChannelStore::open(&root.join("channels.sqlite3")).unwrap()),
                folders: Arc::new(Anywhere(directory.path().to_owned())),
            }),
            chat_parts,
            ..ConversationWiring::default()
        },
    )
    .unwrap();
    let artifacts = match built_artifacts {
        Some(built) => built.get(),
        None => Arc::new(ChatArtifacts::new(service.facts())),
    };
    Library {
        service,
        artifacts,
        metadata,
        store,
        shared,
        _directory: directory,
    }
}

impl Library {
    async fn chat(&self, who: &str, request: &str) -> ConversationId {
        let id = ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap();
        self.service
            .create(
                id.clone(),
                person(who, request),
                RequestedConversation::default(),
            )
            .await
            .unwrap();
        self.service
            .submit(
                id.clone(),
                person(who, &format!("{request}-say")),
                "say".to_owned(),
                SubmittedMessage {
                    uploads: Vec::new(),
                    text: "hello".into(),
                    ..SubmittedMessage::default()
                },
                SubmissionMode::Queue,
            )
            .await
            .unwrap();
        id
    }

    async fn publish(&self, chat: &ConversationId, heads: &[(&str, &str, &str)]) {
        self.publish_from(chat, None, heads).await;
    }

    async fn publish_from(
        &self,
        chat: &ConversationId,
        app: Option<&str>,
        heads: &[(&str, &str, &str)],
    ) {
        let record = self.metadata.load(chat).await.unwrap().unwrap();
        let owner = ArtifactOwner {
            owner: record.owner().clone(),
            app: record.app_namespace().clone(),
        };
        for (artifact, name, media_type) in heads {
            let head = (*artifact, *name, *media_type);
            self.write(chat, owner.clone(), app, head, "one").await;
        }
    }

    async fn publish_text(&self, chat: &ConversationId, head: (&str, &str, &str), text: &str) {
        let record = self.metadata.load(chat).await.unwrap().unwrap();
        let owner = ArtifactOwner {
            owner: record.owner().clone(),
            app: record.app_namespace().clone(),
        };
        self.write(chat, owner, None, head, text).await;
    }

    async fn write(
        &self,
        chat: &ConversationId,
        owner: ArtifactOwner,
        app: Option<&str>,
        (artifact, name, media_type): (&str, &str, &str),
        text: &str,
    ) {
        let source = match app {
            Some(app) => ArtifactSource::App {
                app: ExtensionAppId::new(app).unwrap(),
            },
            None => ArtifactSource::Lease {
                lease: LeaseId::new("lease").unwrap(),
                turn: None,
            },
        };
        self.store
            .write(
                text.into(),
                ArtifactWrite {
                    target: WriteTarget::Named {
                        conversation: chat.clone(),
                        owner,
                        name: ArtifactName::new(name).unwrap(),
                        fresh: artifact_id(artifact),
                        project: None,
                    },
                    ask: VersionAsk::Publish,
                    request: None,
                    version: VersionDraft {
                        media_type: MediaType::parse(media_type).unwrap(),
                        source,
                        author: ActionContext::new("person", "panel", "publish").unwrap(),
                        contributors: Vec::new(),
                        recorded_at_ms: 7,
                    },
                },
            )
            .await
            .unwrap();
    }

    async fn others(&self, count: usize) {
        let owner = ArtifactOwner {
            owner: Owner::person(
                OrganizationId::new("org").unwrap(),
                PrincipalId::new("someone-else").unwrap(),
            ),
            app: AppNamespace::DEFAULT,
        };
        for _ in 0..count {
            let chat = ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap();
            let artifact = uuid::Uuid::new_v4().simple().to_string();
            self.write(
                &chat,
                owner.clone(),
                None,
                (&artifact, "theirs.md", "text/markdown"),
                "one",
            )
            .await;
        }
    }

    async fn page(&self, who: &str, ask: LibraryAsk) -> Result<LibraryPage, ChatPortError> {
        self.artifacts
            .artifact_library(&chat_person(who, "library"), ask)
            .await
    }

    async fn names(&self, who: &str, ask: LibraryAsk) -> Vec<String> {
        self.page(who, ask)
            .await
            .unwrap()
            .rows
            .into_iter()
            .map(|row| row.artifact.name.as_str().to_owned())
            .collect()
    }

    async fn listed(&self, chats: &[&ConversationId]) {
        let ids: Vec<ConversationId> = chats.iter().map(|chat| (*chat).clone()).collect();
        tokio::time::timeout(Duration::from_secs(3), async {
            loop {
                let rows = self
                    .metadata
                    .listed(&ids, false, &Reader::Owner)
                    .await
                    .unwrap();
                if rows.len() == ids.len() {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .expect("every chat has a summary");
    }
}

fn ask(limit: usize) -> LibraryAsk {
    LibraryAsk {
        limit,
        ..LibraryAsk::default()
    }
}

#[tokio::test]
async fn spec_library_005_a_page_lists_own_and_shared_artifacts_and_nothing_else() {
    let library = library(true);
    let own = library.chat(OWNER, "own").await;
    let theirs = library.chat(READER, "theirs").await;
    let unshared = library.chat(OWNER, "unshared").await;
    library.listed(&[&own, &theirs, &unshared]).await;
    library
        .publish(&own, &[("a", "Plan.md", "text/markdown")])
        .await;
    library
        .publish(&theirs, &[("b", "Deck.html", "text/html")])
        .await;
    library
        .publish(&unshared, &[("c", "Secret.md", "text/markdown")])
        .await;

    let page = library.page(READER, ask(10)).await.unwrap();
    assert_eq!(
        page.rows
            .iter()
            .map(|row| (row.artifact.name.as_str(), row.reach))
            .collect::<Vec<_>>(),
        [("Deck.html", LibraryReach::Own)],
        "nothing of a chat that is not shared is paged"
    );
    assert!(page.whole);

    library
        .shared
        .with_reader
        .lock()
        .unwrap()
        .push((own.to_string(), None));
    let page = library.page(READER, ask(10)).await.unwrap();
    assert_eq!(
        page.rows
            .iter()
            .map(|row| (row.artifact.name.as_str(), row.reach, row.kind))
            .collect::<Vec<_>>(),
        [
            ("Deck.html", LibraryReach::Own, ArtifactKind::Page),
            ("Plan.md", LibraryReach::Share, ArtifactKind::Document),
        ]
    );
    assert_eq!(page.next, None);
    assert_eq!(
        library.names(OWNER, ask(10)).await,
        ["Secret.md", "Plan.md"],
        "the owner lists their own chats only"
    );

    library.shared.with_reader.lock().unwrap().clear();
    assert_eq!(
        library.names(READER, ask(10)).await,
        ["Deck.html"],
        "a stopped share stops the next page giving its chat's rows"
    );
}

#[tokio::test]
async fn spec_library_005_an_expired_share_admits_nothing() {
    let library = library(true);
    let own = library.chat(OWNER, "own").await;
    library.listed(&[&own]).await;
    library
        .publish(&own, &[("a", "Plan.md", "text/markdown")])
        .await;
    library
        .shared
        .with_reader
        .lock()
        .unwrap()
        .push((own.to_string(), Some(1)));
    assert!(library.names(READER, ask(10)).await.is_empty());
}

#[tokio::test]
async fn spec_library_005_pages_follow_the_cursor_and_filters_narrow_them() {
    let library = library(true);
    let own = library.chat(OWNER, "own").await;
    library.listed(&[&own]).await;
    library
        .publish(
            &own,
            &[
                ("a", "Plan.md", "text/markdown"),
                ("b", "Deck.html", "text/html"),
                ("c", "Shot.png", "image/png"),
            ],
        )
        .await;
    let first = library.page(OWNER, ask(2)).await.unwrap();
    assert_eq!(
        first
            .rows
            .iter()
            .map(|row| row.artifact.name.as_str())
            .collect::<Vec<_>>(),
        ["Shot.png", "Deck.html"]
    );
    let next = first.next.expect("a full page names where the next starts");
    let second = library
        .page(
            OWNER,
            LibraryAsk {
                cursor: Some(LibraryCursor {
                    incarnation: first.incarnation.clone(),
                    seq: next.seq,
                    at: None,
                }),
                ..ask(2)
            },
        )
        .await
        .unwrap();
    assert_eq!(
        second
            .rows
            .iter()
            .map(|row| row.artifact.name.as_str())
            .collect::<Vec<_>>(),
        ["Plan.md"]
    );
    assert_eq!(second.next, None);

    assert_eq!(
        library
            .names(
                OWNER,
                LibraryAsk {
                    kind: Some(ArtifactKind::Image),
                    ..ask(10)
                }
            )
            .await,
        ["Shot.png"]
    );
    assert_eq!(
        library
            .names(
                OWNER,
                LibraryAsk {
                    query: Some("PLA".into()),
                    ..ask(10)
                }
            )
            .await,
        ["Plan.md"],
        "the query is case folded"
    );
    assert!(library
        .names(
            OWNER,
            LibraryAsk {
                reach: Some(LibraryReach::Share),
                ..ask(10)
            }
        )
        .await
        .is_empty());
    assert_eq!(
        library
            .names(
                OWNER,
                LibraryAsk {
                    channel: Some(ChannelId::DEFAULT.to_owned()),
                    ..ask(10)
                }
            )
            .await
            .len(),
        3,
        "a chat placed in no channel is in the default channel"
    );
    assert!(library
        .names(
            OWNER,
            LibraryAsk {
                channel: Some("ch_aaaaaaaaaa".to_owned()),
                ..ask(10)
            }
        )
        .await
        .is_empty());
}

#[tokio::test]
async fn spec_library_011_a_first_page_names_the_kinds_every_filter_but_kind_keeps() {
    let library = library(true);
    let own = library.chat(OWNER, "own").await;
    library.listed(&[&own]).await;
    library
        .publish(
            &own,
            &[
                ("a", "Plan.md", "text/markdown"),
                ("b", "Deck.html", "text/html"),
                ("c", "Shot.png", "image/png"),
                ("d", "Plan.png", "image/png"),
            ],
        )
        .await;

    let first = library.page(OWNER, ask(1)).await.unwrap();
    assert_eq!(first.rows.len(), 1, "a full page still counts every kind");
    assert_eq!(
        first.kinds,
        Some(vec![
            ArtifactKind::Document,
            ArtifactKind::Page,
            ArtifactKind::Image
        ]),
        "in ArtifactKind order, each once"
    );

    let images = library
        .page(
            OWNER,
            LibraryAsk {
                kind: Some(ArtifactKind::Image),
                ..ask(10)
            },
        )
        .await
        .unwrap();
    assert_eq!(images.rows.len(), 2);
    assert_eq!(
        images.kinds, first.kinds,
        "the kind filter narrows the rows, never the kinds offered"
    );

    let planned = library
        .page(
            OWNER,
            LibraryAsk {
                query: Some("plan".into()),
                ..ask(10)
            },
        )
        .await
        .unwrap();
    assert_eq!(
        planned.kinds,
        Some(vec![ArtifactKind::Document, ArtifactKind::Image]),
        "every other filter narrows the kinds"
    );
    assert_eq!(
        library
            .page(
                OWNER,
                LibraryAsk {
                    reach: Some(LibraryReach::Share),
                    ..ask(10)
                },
            )
            .await
            .unwrap()
            .kinds,
        Some(vec![]),
        "nothing shared names no kind"
    );

    let next = first.next.expect("more rows remain");
    let second = library
        .page(
            OWNER,
            LibraryAsk {
                cursor: Some(LibraryCursor {
                    incarnation: first.incarnation.clone(),
                    seq: next.seq,
                    at: None,
                }),
                ..ask(1)
            },
        )
        .await
        .unwrap();
    assert_eq!(second.kinds, None, "only a first page names kinds");
    let two = library.page(OWNER, ask(2)).await.unwrap();
    assert_eq!(
        second.rows[0].artifact.name, two.rows[1].artifact.name,
        "counting kinds past a full page leaves its next where the page ended"
    );
}

#[tokio::test]
async fn spec_plugin_010_library_filters_by_app() {
    let library = library(true);
    let own = library.chat(OWNER, "own").await;
    let study = library.chat(OWNER, "study").await;
    let notes = library.chat(OWNER, "notes").await;
    let theirs = library.chat(READER, "theirs").await;
    library.listed(&[&own, &study, &notes, &theirs]).await;
    library
        .publish(&own, &[("a", "Plan.md", "text/markdown")])
        .await;
    library
        .publish_from(
            &study,
            Some("student-workspace"),
            &[
                ("b", "Sheet.md", "text/markdown"),
                ("c", "Chart.png", "image/png"),
            ],
        )
        .await;
    library
        .publish_from(&notes, Some("notes"), &[("d", "Note.html", "text/html")])
        .await;
    library
        .publish_from(
            &theirs,
            Some("hidden-app"),
            &[("e", "Secret.md", "text/markdown")],
        )
        .await;
    let app = |id: &str| ExtensionAppId::new(id).unwrap();

    let first = library.page(OWNER, ask(10)).await.unwrap();
    assert_eq!(
        first.apps,
        Some(vec![app("notes"), app("student-workspace")]),
        "the apps of every readable artifact, in id order; an unreadable chat names none"
    );
    let study_rows: Vec<_> = first
        .rows
        .iter()
        .filter(|row| row.artifact.source.app() == Some(&app("student-workspace")))
        .map(|row| row.artifact.name.as_str().to_owned())
        .collect();
    assert_eq!(study_rows, vec!["Chart.png", "Sheet.md"]);

    let by_app = library
        .page(
            OWNER,
            LibraryAsk {
                app: Some(app("student-workspace")),
                ..ask(10)
            },
        )
        .await
        .unwrap();
    assert_eq!(
        by_app
            .rows
            .iter()
            .map(|row| row.artifact.name.as_str())
            .collect::<Vec<_>>(),
        vec!["Chart.png", "Sheet.md"]
    );
    assert_eq!(
        by_app.apps, first.apps,
        "the app filter narrows the rows, never the apps offered"
    );
    assert_eq!(
        by_app.kinds,
        Some(vec![ArtifactKind::Document, ArtifactKind::Image]),
        "the app filter narrows the kinds"
    );

    let images = library
        .page(
            OWNER,
            LibraryAsk {
                kind: Some(ArtifactKind::Image),
                ..ask(10)
            },
        )
        .await
        .unwrap();
    assert_eq!(
        images.apps,
        Some(vec![app("student-workspace")]),
        "every other filter narrows the apps"
    );

    let none = library
        .page(
            OWNER,
            LibraryAsk {
                app: Some(app("hidden-app")),
                ..ask(10)
            },
        )
        .await
        .unwrap();
    assert!(
        none.rows.is_empty(),
        "an app filter reaches no chat the caller cannot read"
    );

    let later = library
        .page(
            OWNER,
            LibraryAsk {
                cursor: Some(LibraryCursor {
                    incarnation: first.incarnation.clone(),
                    seq: u64::MAX,
                    at: None,
                }),
                ..ask(10)
            },
        )
        .await
        .unwrap();
    assert_eq!(later.apps, None, "only a first page names apps");
}

#[tokio::test]
async fn spec_plugin_010_library_apps_past_their_bound_are_absent() {
    let library = library(true);
    let own = library.chat(OWNER, "own").await;
    library.listed(&[&own]).await;
    for count in 1..=LIBRARY_APPS + 1 {
        library
            .publish_from(
                &own,
                Some(&format!("app-{count}")),
                &[(
                    &format!("{count:032x}"),
                    &format!("Sheet {count}.md"),
                    "text/markdown",
                )],
            )
            .await;
        if count < LIBRARY_APPS {
            continue;
        }
        let page = library.page(OWNER, ask(1)).await.unwrap();
        assert_eq!(
            page.apps.map(|apps| apps.len()),
            (count <= LIBRARY_APPS).then_some(count),
            "{count} apps"
        );
        assert!(page.kinds.is_some(), "the kinds are named either way");
    }
}

#[tokio::test]
async fn spec_library_006_a_cursor_from_another_listing_file_is_refused() {
    let library = library(true);
    let refused = library
        .page(
            OWNER,
            LibraryAsk {
                cursor: Some(LibraryCursor {
                    incarnation: "0".repeat(32),
                    seq: 1,
                    at: None,
                }),
                ..ask(10)
            },
        )
        .await;
    assert!(matches!(refused, Err(ChatPortError::InvalidInput)));
    let empty = library
        .page(
            OWNER,
            LibraryAsk {
                query: Some(String::new()),
                ..ask(10)
            },
        )
        .await;
    assert!(matches!(empty, Err(ChatPortError::InvalidInput)));
    assert!(matches!(
        library.page(OWNER, ask(0)).await,
        Err(ChatPortError::InvalidInput)
    ));
}

#[tokio::test]
async fn spec_library_006_whole_is_false_only_while_a_reach_cannot_be_decided() {
    let library = library(true);
    let own = library.chat(OWNER, "own").await;
    library.listed(&[&own]).await;
    library
        .publish(&own, &[("a", "Plan.md", "text/markdown")])
        .await;
    assert!(library.page(READER, ask(10)).await.unwrap().whole);
    library.shared.down.store(true, Ordering::SeqCst);
    let page = library.page(READER, ask(10)).await.unwrap();
    assert!(!page.whole, "a share that could not be read is not a no");
    assert!(page.rows.is_empty());
    assert_eq!(page.kinds, None, "kinds are named whole or not at all");
    library.shared.down.store(false, Ordering::SeqCst);
    assert!(library.page(READER, ask(10)).await.unwrap().whole);
}

#[tokio::test]
async fn spec_library_006_a_gateway_with_no_listing_answers_the_method_unavailable() {
    let library = library(false);
    assert!(matches!(
        library.page(OWNER, ask(10)).await,
        Err(ChatPortError::MethodUnavailable)
    ));
}

const OTHER_CHATS: usize = 5_000;

const PAGE_BUDGET: Duration = Duration::from_secs(5);

#[tokio::test]
async fn spec_library_007_a_page_does_bounded_work_over_five_thousand_chats_it_may_not_read() {
    let library = library(true);
    let mut chats = Vec::new();
    for index in 0..20 {
        chats.push(library.chat(OWNER, &format!("own-{index}")).await);
    }
    library.listed(&chats.iter().collect::<Vec<_>>()).await;
    for (index, chat) in chats.iter().enumerate() {
        let artifact = format!("{index:032x}");
        library
            .publish(chat, &[(artifact.as_str(), "mine.md", "text/markdown")])
            .await;
    }
    library.others(OTHER_CHATS).await;

    let mut walked = Vec::new();
    let mut cursor = None;
    let mut pages = 0;
    loop {
        let started = std::time::Instant::now();
        let page = library
            .page(
                OWNER,
                LibraryAsk {
                    cursor: cursor.clone(),
                    ..ask(50)
                },
            )
            .await
            .unwrap();
        assert!(
            started.elapsed() < PAGE_BUDGET,
            "a page over {OTHER_CHATS} unreadable chats took {:?}",
            started.elapsed()
        );
        if pages == 0 {
            assert_eq!(
                (page.kinds, page.apps),
                (None, None),
                "more chats than it admits to name kinds, so it names none"
            );
        }
        pages += 1;
        walked.extend(page.rows.into_iter().filter_map(|row| row.conversation));
        match page.next {
            Some(next) => {
                cursor = Some(LibraryCursor {
                    incarnation: page.incarnation,
                    seq: next.seq,
                    at: None,
                })
            }
            None => break,
        }
    }
    assert!(
        pages >= 2,
        "the scan budget ends a page before it reads every row"
    );
    let mut expected: Vec<ConversationId> = chats.into_iter().rev().collect();
    let mut seen = walked.clone();
    seen.sort_by_key(ToString::to_string);
    seen.dedup();
    assert_eq!(seen.len(), walked.len(), "no row is given twice");
    assert_eq!(
        walked,
        std::mem::take(&mut expected),
        "every own row, newest first"
    );
}

#[test]
fn spec_library_005_every_policy_that_permits_artifact_read_names_its_reach() {
    let mut permitting: Vec<&str> = CONVERSATION_POLICIES
        .iter()
        .flat_map(|source| source.split("@id(\"").skip(1))
        .filter(|policy| {
            policy.contains("permit")
                && policy.contains("Action::\"artifact.read\"")
                && policy.contains("principal is NessaConversation::Person")
                && !policy.contains("resource is NessaConversation::Artifact")
        })
        .map(|policy| policy.split('"').next().unwrap())
        .collect();
    permitting.sort_unstable();
    assert_eq!(
        permitting,
        [
            APP_ARTIFACT_READS[0],
            APP_ARTIFACT_READS[1],
            OWNER_ARTIFACT_READ,
            SHARE_READ
        ],
        "a new person permit of artifacts.read needs its Library reach in library_reach"
    );
}

#[tokio::test]
async fn spec_library_005_a_name_query_matches_the_folded_name_whatever_its_characters() {
    let library = library(true);
    let own = library.chat(OWNER, "own").await;
    library.listed(&[&own]).await;
    library
        .publish(
            &own,
            &[
                ("a", "Q3_Plan.md", "text/markdown"),
                ("b", "Q3-Plan.md", "text/markdown"),
                ("c", "100%.md", "text/markdown"),
                ("d", "ΟΔΟΣ.md", "text/markdown"),
            ],
        )
        .await;
    let found = |query: &str| LibraryAsk {
        query: Some(query.into()),
        ..ask(10)
    };
    assert_eq!(library.names(OWNER, found("q3_")).await, ["Q3_Plan.md"]);
    assert_eq!(library.names(OWNER, found("%")).await, ["100%.md"]);
    assert_eq!(
        library.names(OWNER, found("plan")).await,
        ["Q3-Plan.md", "Q3_Plan.md"]
    );
    assert_eq!(
        library.names(OWNER, found("οσ")).await,
        ["ΟΔΟΣ.md"],
        "a final sigma folds as any sigma"
    );
}

#[tokio::test]
async fn spec_library_029_a_query_finds_the_shown_title() {
    let library = library(true);
    let own = library.chat(OWNER, "own").await;
    library.listed(&[&own]).await;
    let plan = ("a", "doc_7.md", "text/markdown");
    library
        .publish_text(&own, plan, "# Q3 *launch* plan\n")
        .await;
    library
        .publish(&own, &[("b", "notes.md", "text/markdown")])
        .await;
    for query in ["LAUNCH PLAN", "doc_7"] {
        let found = LibraryAsk {
            query: Some(query.into()),
            ..ask(10)
        };
        let page = library.page(OWNER, found).await.unwrap();
        let titles: Vec<_> = page
            .rows
            .iter()
            .map(|row| row.artifact.title.as_ref().map(|title| title.as_str()))
            .collect();
        assert_eq!(titles, [Some("Q3 launch plan")], "{query}");
        assert_eq!(page.kinds.unwrap().len(), 1, "{query}");
    }
}

#[tokio::test]
async fn spec_library_007_a_query_that_matches_nothing_still_reads_a_bounded_page() {
    let library = library(true);
    let own = library.chat(OWNER, "own").await;
    library.listed(&[&own]).await;
    library.others(OTHER_CHATS).await;
    let mut cursor = None;
    let mut pages = 0;
    loop {
        let page = library
            .page(
                OWNER,
                LibraryAsk {
                    cursor: cursor.clone(),
                    query: Some("matches no row".into()),
                    ..ask(50)
                },
            )
            .await
            .unwrap();
        assert!(page.rows.is_empty());
        pages += 1;
        match page.next {
            Some(next) => {
                cursor = Some(LibraryCursor {
                    incarnation: page.incarnation,
                    seq: next.seq,
                    at: None,
                })
            }
            None => break,
        }
    }
    assert_eq!(
        pages,
        OTHER_CHATS.div_ceil(LIBRARY_SCAN_BUDGET),
        "each page reads at most the scan budget of rows, and the last names no next"
    );
}

fn recent(limit: usize) -> LibraryAsk {
    LibraryAsk {
        sort: LibrarySort::Recent,
        limit,
        ..LibraryAsk::default()
    }
}

impl Library {
    async fn open(
        &self,
        who: &str,
        chat: &ConversationId,
        artifact: &str,
    ) -> Result<bool, ChatPortError> {
        self.artifacts
            .artifact_opened(
                &chat_person(who, "open"),
                &ArtifactReach::Chat(chat.clone(), CommentReader::Checked),
                &artifact_id(artifact),
            )
            .await
    }
}

const ARTIFACT_A: &str = "a0000000000040008000000000000001";
const ARTIFACT_B: &str = "a0000000000040008000000000000002";

#[tokio::test]
async fn spec_library_008_an_open_puts_the_artifact_first_in_the_openers_recents() {
    let library = library(true);
    let own = library.chat(OWNER, "own").await;
    library.listed(&[&own]).await;
    library
        .publish(
            &own,
            &[
                (ARTIFACT_A, "Plan.md", "text/markdown"),
                (ARTIFACT_B, "Deck.html", "text/html"),
            ],
        )
        .await;
    assert_eq!(
        library.names(OWNER, recent(10)).await,
        ["Deck.html", "Plan.md"]
    );
    assert!(library.open(OWNER, &own, ARTIFACT_A).await.unwrap());
    assert!(
        !library.open(OWNER, &own, ARTIFACT_A).await.unwrap(),
        "a second open within a minute writes nothing"
    );
    let page = library.page(OWNER, recent(10)).await.unwrap();
    assert_eq!(
        page.rows
            .iter()
            .map(|row| (row.artifact.name.as_str(), row.artifact.opened_at_ms))
            .collect::<Vec<_>>(),
        [("Plan.md", Some(1_700_000_000_123)), ("Deck.html", None)]
    );
    assert_eq!(
        library.names(OWNER, ask(10)).await,
        ["Deck.html", "Plan.md"],
        "the newest order is unchanged by an open"
    );
}

#[tokio::test]
async fn spec_library_008_only_a_reader_of_the_chat_marks_it_and_a_revoked_share_shows_nothing() {
    let library = library(true);
    let own = library.chat(OWNER, "own").await;
    library.listed(&[&own]).await;
    library
        .publish(&own, &[(ARTIFACT_A, "Plan.md", "text/markdown")])
        .await;
    assert!(
        matches!(
            library.open(READER, &own, ARTIFACT_A).await,
            Err(ChatPortError::NotFound)
        ),
        "no share, no mark"
    );
    library
        .shared
        .with_reader
        .lock()
        .unwrap()
        .push((own.to_string(), None));
    assert!(library.open(READER, &own, ARTIFACT_A).await.unwrap());
    let page = library.page(READER, recent(10)).await.unwrap();
    assert_eq!(page.rows[0].artifact.opened_at_ms, Some(1_700_000_000_123));
    assert_eq!(
        library.page(OWNER, recent(10)).await.unwrap().rows[0]
            .artifact
            .opened_at_ms,
        None,
        "the reader's mark is theirs alone"
    );
    library.shared.with_reader.lock().unwrap().clear();
    assert!(
        library
            .page(READER, recent(10))
            .await
            .unwrap()
            .rows
            .is_empty(),
        "after the revoke neither the row nor the mark is shown"
    );
}

#[tokio::test]
async fn spec_library_010_a_recent_cursor_carries_its_place_and_a_mismatched_one_is_refused() {
    let library = library(true);
    let own = library.chat(OWNER, "own").await;
    library.listed(&[&own]).await;
    library
        .publish(
            &own,
            &[
                (ARTIFACT_A, "Plan.md", "text/markdown"),
                (ARTIFACT_B, "Deck.html", "text/html"),
            ],
        )
        .await;
    library.open(OWNER, &own, ARTIFACT_A).await.unwrap();
    let first = library.page(OWNER, recent(1)).await.unwrap();
    assert_eq!(first.rows[0].artifact.name.as_str(), "Plan.md");
    let next = first.next.expect("a second row remains");
    assert_eq!(next.at, 1_700_000_000_123);
    let cursor = |at| LibraryCursor {
        incarnation: first.incarnation.clone(),
        seq: next.seq,
        at,
    };
    let second = library
        .page(
            OWNER,
            LibraryAsk {
                cursor: Some(cursor(Some(next.at))),
                ..recent(1)
            },
        )
        .await
        .unwrap();
    assert_eq!(second.rows[0].artifact.name.as_str(), "Deck.html");
    assert_eq!(second.next, None);
    for refused in [
        LibraryAsk {
            cursor: Some(cursor(None)),
            ..recent(1)
        },
        LibraryAsk {
            cursor: Some(cursor(Some(next.at))),
            ..ask(1)
        },
    ] {
        assert!(matches!(
            library.page(OWNER, refused).await,
            Err(ChatPortError::InvalidInput)
        ));
    }
}

#[tokio::test]
async fn spec_library_010_a_gateway_with_no_listing_marks_nothing() {
    let library = library(false);
    let own = library.chat(OWNER, "own").await;
    assert!(matches!(
        library.open(OWNER, &own, ARTIFACT_A).await,
        Err(ChatPortError::MethodUnavailable)
    ));
}

#[tokio::test]
async fn spec_library_005_an_artifact_whose_chat_was_deleted_stays_in_its_owners_library() {
    let library = library(true);
    let own = library.chat(OWNER, "own").await;
    library.listed(&[&own]).await;
    library
        .publish(&own, &[(ARTIFACT_A, "Plan.md", "text/markdown")])
        .await;
    library
        .shared
        .with_reader
        .lock()
        .unwrap()
        .push((own.to_string(), None));
    assert_eq!(library.names(READER, ask(10)).await, ["Plan.md"]);
    library
        .service
        .delete(own.clone(), person(OWNER, "delete"))
        .await
        .unwrap();
    let page = library.page(OWNER, ask(10)).await.unwrap();
    let row = &page.rows[0];
    assert_eq!(page.rows.len(), 1);
    assert_eq!(row.artifact.name.as_str(), "Plan.md");
    assert_eq!(
        (row.conversation.as_ref(), row.title.as_ref(), row.reach),
        (None, None, LibraryReach::Own)
    );
    assert!(
        library.names(READER, ask(10)).await.is_empty(),
        "a share of the chat ends with the chat"
    );
}

#[tokio::test]
async fn spec_library_005_an_artifact_two_chats_link_is_one_row_reached_through_either() {
    let library = library(true);
    let made_in = library.chat(OWNER, "made").await;
    let other = library.chat(OWNER, "other").await;
    library.listed(&[&made_in, &other]).await;
    library
        .publish(&made_in, &[(ARTIFACT_A, "Plan.md", "text/markdown")])
        .await;
    library
        .store
        .link(
            artifact_id(ARTIFACT_A),
            other.clone(),
            ActionContext::new(OWNER, "panel", "link").unwrap(),
            8,
        )
        .await
        .unwrap();
    library
        .shared
        .with_reader
        .lock()
        .unwrap()
        .push((other.to_string(), None));
    let chats = |page: LibraryPage| -> Vec<_> {
        page.rows
            .into_iter()
            .map(|row| (row.conversation, row.reach))
            .collect()
    };
    assert_eq!(
        chats(library.page(OWNER, ask(10)).await.unwrap()),
        [(Some(made_in), LibraryReach::Own)]
    );
    assert_eq!(
        chats(library.page(READER, ask(10)).await.unwrap()),
        [(Some(other), LibraryReach::Share)],
        "the row names only a chat this reader may open"
    );
}

#[tokio::test]
async fn spec_artstore_013_a_chats_deletion_keeps_or_takes_its_artifacts_and_never_both() {
    let library = library(true);
    let kept = library.chat(OWNER, "kept").await;
    let taken = library.chat(OWNER, "taken").await;
    library.listed(&[&kept, &taken]).await;
    for (chat, artifact, name) in [
        (&kept, ARTIFACT_A, "Kept.md"),
        (&taken, ARTIFACT_B, "Taken.md"),
    ] {
        library
            .publish(chat, &[(artifact, name, "text/markdown")])
            .await;
    }
    let delete = |chat: &ConversationId, action: &str, artifacts| {
        library
            .service
            .delete_with(chat.clone(), person(OWNER, action), artifacts)
    };
    delete(&kept, "one", DeleteChatArtifacts::Keep)
        .await
        .unwrap();
    delete(&taken, "two", DeleteChatArtifacts::Delete)
        .await
        .unwrap();
    assert_eq!(library.names(OWNER, ask(10)).await, ["Kept.md"]);

    assert!(matches!(
        delete(&kept, "one", DeleteChatArtifacts::Delete).await,
        Err(ConversationError::IdempotencyConflict)
    ));
    delete(&taken, "two", DeleteChatArtifacts::Delete)
        .await
        .unwrap();
    assert_eq!(
        library.names(OWNER, ask(10)).await,
        ["Kept.md"],
        "a deletion asked again changes nothing more"
    );
}

fn faulty_library() -> (Library, Faults<RecordsFault>) {
    let faults = Faults::default();
    let store = ArtifactStore::new(
        Arc::new(FaultyRecords::new(
            Arc::new(MemoryRecords::default()),
            faults.clone(),
        )),
        Arc::new(MemoryBytes::default()),
    );
    (library_with_store(Some(store)), faults)
}

#[tokio::test]
async fn spec_artstore_011_a_chat_opens_when_its_artifacts_cannot_be_read() {
    let (library, faults) = faulty_library();
    let own = library.chat(OWNER, "own").await;
    library
        .publish(&own, &[(ARTIFACT_A, "Plan.md", "text/markdown")])
        .await;
    let read = || async {
        library
            .service
            .read(own.clone(), person(OWNER, "read"))
            .await
            .unwrap()
    };
    let known = read().await;
    assert_eq!((known.artifacts_total, known.artifacts_unread), (1, false));
    faults.next(RecordsFault::Offline);
    let unread = read().await;
    assert!(unread.artifacts.is_empty() && unread.artifacts_unread);
    let links = |revision: &str| revision.split_once(":art:").unwrap().1.to_owned();
    assert_eq!(links(&unread.revision), "unread");
    let again = read().await;
    assert_eq!(links(&again.revision), links(&known.revision));
    assert_eq!((again.artifacts.len(), again.artifacts_unread), (1, false));
}

#[tokio::test]
async fn spec_artstore_011_a_chat_shows_what_it_links_to_and_says_when_that_changes() {
    let library = library(true);
    let own = library.chat(OWNER, "own").await;
    let read = || async {
        library
            .service
            .read(own.clone(), person(OWNER, "read"))
            .await
            .unwrap()
    };
    let links = |revision: &str| Some(revision.split_once(":art:")?.1.to_owned());
    let empty = read().await;
    assert!(empty.artifacts.is_empty());
    library
        .publish(
            &own,
            &[
                (ARTIFACT_A, "Plan.md", "text/markdown"),
                (ARTIFACT_B, "Deck.html", "text/html"),
            ],
        )
        .await;
    let two = read().await;
    assert_eq!(two.artifacts_total, 2);
    assert_ne!(links(&two.revision), links(&empty.revision));
    assert_eq!(links(&read().await.revision), links(&two.revision));
    library
        .artifacts
        .delete_artifact(chat_person(OWNER, "remove"), artifact_id(ARTIFACT_A))
        .await
        .unwrap();
    let one = read().await;
    assert_ne!(links(&one.revision), links(&two.revision));
    assert_eq!(
        one.artifacts
            .iter()
            .map(|artifact| artifact.name.as_str())
            .collect::<Vec<_>>(),
        ["Deck.html"]
    );
}
