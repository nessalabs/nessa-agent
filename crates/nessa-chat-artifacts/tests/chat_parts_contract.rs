use async_trait::async_trait;
use nessa_agent_domain::common::value_objects::MediaType;
use nessa_agent_ports::agent_execution::{
    permissions::ActionContext,
    sessions::{ArtifactId, ArtifactName, ArtifactSource, LeaseWrite},
};
use nessa_artifacts::{
    application::{
        ArtifactOwner, ArtifactStore, ArtifactWrite, VersionAsk, VersionDraft, WriteTarget,
    },
    domain::{Place, ProjectId},
    infrastructure::{MemoryBytes, MemoryRecords},
};
use nessa_auth::domain::AppNamespace;
use nessa_auth_core::{OrganizationId, Owner, PrincipalId};
use nessa_chat_artifacts::ChatArtifacts;
use nessa_chat_ports::{
    ChatAdmission, ChatArtifactAction, ChatCaller, ChatDeleted, ChatDeletionDisposition, ChatFacts,
    ChatFolder, ChatLibraryDecision, ChatOwner, ChatOwnersSteady, ChatParts, ChatPortError,
    LeaseWriteWork, OwnerChanged, ProjectLeft, WritingApp,
};
use nessa_conversation_core::ConversationId;
use nessa_types::app_identity::ExtensionAppId;
use std::any::Any;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;

struct StubFacts {
    admission: Arc<RwLock<()>>,
    owner_moves: Arc<RwLock<()>>,
}

impl StubFacts {
    fn new(owner_moves: Arc<RwLock<()>>) -> Self {
        Self {
            admission: Arc::new(RwLock::new(())),
            owner_moves,
        }
    }
}

#[async_trait]
impl ChatFacts for StubFacts {
    async fn admit(&self) -> Result<ChatAdmission, ChatPortError> {
        Ok(ChatAdmission::new(self.admission.clone().read_owned().await))
    }

    async fn owners_steady(&self) -> ChatOwnersSteady {
        ChatOwnersSteady::new(self.owner_moves.clone().read_owned().await)
    }

    async fn retired(&self) {}

    fn is_retiring(&self) -> bool {
        false
    }

    fn now_ms(&self) -> u64 {
        1_000
    }

    fn notify_changed(&self, _conversation: &ConversationId) {}

    async fn is_running(&self, _conversation: &ConversationId) -> bool {
        false
    }

    async fn while_lease_writes(
        &self,
        _conversation: &ConversationId,
        _lease: &LeaseWrite,
        _work: LeaseWriteWork,
    ) -> Result<Box<dyn Any + Send>, ChatPortError> {
        Err(ChatPortError::LeaseEnded)
    }

    async fn folder(&self, _conversation: &ConversationId) -> Result<ChatFolder, ChatPortError> {
        Ok(ChatFolder::Missing)
    }

    async fn conversation_owner(
        &self,
        _conversation: &ConversationId,
    ) -> Result<Option<ChatOwner>, ChatPortError> {
        Ok(None)
    }

    async fn admit_chat(
        &self,
        _action: ChatArtifactAction,
        _conversation: &ConversationId,
        _caller: &ChatCaller,
        _use_answerer: bool,
    ) -> Result<ChatOwner, ChatPortError> {
        Err(ChatPortError::NotFound)
    }

    fn may_on_artifact(
        &self,
        _action: ChatArtifactAction,
        _caller: &ChatCaller,
        _caller_app: Option<&ExtensionAppId>,
        _owner: &Owner,
        _owner_app: Option<&ExtensionAppId>,
    ) -> Result<bool, ChatPortError> {
        Ok(true)
    }

    fn may_in_library(
        &self,
        _action: ChatArtifactAction,
        _caller: &ChatCaller,
        _owner: &Owner,
    ) -> Result<bool, ChatPortError> {
        Ok(true)
    }

    async fn library_conversations(
        &self,
        _caller: &ChatCaller,
        _conversations: Vec<ConversationId>,
    ) -> Result<HashMap<ConversationId, ChatLibraryDecision>, ChatPortError> {
        Ok(HashMap::new())
    }

    async fn project_owner(
        &self,
        _caller: &ChatCaller,
        _project_id: &str,
    ) -> Result<Option<Owner>, ChatPortError> {
        Ok(None)
    }

    async fn listed_projects(
        &self,
        _conversations: Vec<ConversationId>,
    ) -> Result<HashMap<ConversationId, String>, ChatPortError> {
        Ok(HashMap::new())
    }

    fn writing_app(&self, _caller: &ChatCaller) -> Result<Option<WritingApp>, ChatPortError> {
        Ok(None)
    }
}

fn memory_store() -> ArtifactStore {
    ArtifactStore::new(
        Arc::new(MemoryRecords::default()),
        Arc::new(MemoryBytes::default()),
    )
}

fn person_owner(user: &str) -> Owner {
    Owner::person(
        OrganizationId::new("org-1").expect("org"),
        PrincipalId::new(user).expect("principal"),
    )
}

fn actor(user: &str, action: &str) -> ActionContext {
    ActionContext::new(user, "web", action).expect("actor")
}

async fn write_chat_artifact(
    store: &ArtifactStore,
    conversation: &ConversationId,
    owner: ArtifactOwner,
    name: &str,
    id_byte: u8,
    project: Option<ProjectId>,
) -> ArtifactId {
    let id = ArtifactId::from_bytes([id_byte; 16]);
    store
        .write(
            b"hello world".to_vec(),
            ArtifactWrite {
                target: WriteTarget::Named {
                    conversation: conversation.clone(),
                    owner,
                    name: ArtifactName::new(name.to_owned()).expect("name"),
                    fresh: id,
                    project,
                },
                ask: VersionAsk::Publish,
                request: None,
                version: VersionDraft {
                    media_type: MediaType::parse("text/plain").expect("media"),
                    source: ArtifactSource::Person,
                    author: actor("user-1", "publish"),
                    contributors: Vec::new(),
                    recorded_at_ms: 100,
                },
            },
        )
        .await
        .expect("write artifact");
    id
}

#[tokio::test]
async fn app_namespaced_chat_deletion_matches_same_owner_identically() {
    let owner_moves = Arc::new(RwLock::new(()));
    let store = memory_store();
    let artifacts = ChatArtifacts::new(Arc::new(StubFacts::new(owner_moves)));
    artifacts.bind_artifacts(store.clone(), [0x11; 16]);

    let owner = person_owner("user-1");
    let app_a = ExtensionAppId::new("plugin-a").expect("app-a");
    let app_b = ExtensionAppId::new("plugin-b").expect("app-b");

    let chat_app_a = ConversationId::new("00000000-0000-4000-8000-000000000011").expect("conv");
    let chat_default = ConversationId::new("00000000-0000-4000-8000-000000000012").expect("conv");

    let art_app_a = write_chat_artifact(
        &store,
        &chat_app_a,
        ArtifactOwner {
            owner: owner.clone(),
            app: AppNamespace::Extension(app_a.clone()),
        },
        "a.txt",
        1,
        None,
    )
    .await;
    let art_app_b = write_chat_artifact(
        &store,
        &chat_default,
        ArtifactOwner {
            owner: owner.clone(),
            app: AppNamespace::Extension(app_b.clone()),
        },
        "b.txt",
        2,
        None,
    )
    .await;
    store
        .link(art_app_b, chat_app_a.clone(), actor("user-1", "link-b"), 101)
        .await
        .expect("link b into app_a chat");

    let art_default = write_chat_artifact(
        &store,
        &chat_default,
        ArtifactOwner {
            owner: owner.clone(),
            app: AppNamespace::Nessa,
        },
        "default.txt",
        3,
        None,
    )
    .await;

    artifacts
        .chat_deleted(&ChatDeleted {
            conversation: chat_app_a.clone(),
            owner: owner.clone(),
            app: Some(app_a.clone()),
            disposition: ChatDeletionDisposition::DeleteArtifacts,
            by: actor("user-1", "del-a"),
            requested_at_ms: 200,
        })
        .await
        .expect("delete app_a chat");

    assert!(
        store.artifact(art_app_a).await.expect("get a").is_none(),
        "artifact in same app namespace must be deleted"
    );
    assert!(
        store.artifact(art_app_b).await.expect("get b").is_some(),
        "artifact in different app namespace must only be unlinked, not deleted"
    );
    assert!(
        !store
            .chats(art_app_b)
            .await
            .expect("chats b")
            .iter()
            .any(|link| link.conversation == chat_app_a),
        "artifact in different app namespace must be unlinked from deleted chat"
    );

    artifacts
        .chat_deleted(&ChatDeleted {
            conversation: chat_default.clone(),
            owner: owner.clone(),
            app: None,
            disposition: ChatDeletionDisposition::DeleteArtifacts,
            by: actor("user-1", "del-default"),
            requested_at_ms: 201,
        })
        .await
        .expect("delete default chat");

    assert!(
        store
            .artifact(art_default)
            .await
            .expect("get default")
            .is_none(),
        "artifact in default namespace must be deleted"
    );
    assert!(
        store.artifact(art_app_b).await.expect("get b").is_some(),
        "app-b artifact must survive default-namespace chat deletion"
    );
}

#[tokio::test]
async fn owner_changed_and_leave_project_complete_while_owner_moving_is_held() {
    let owner_moves = Arc::new(RwLock::new(()));
    let store = memory_store();
    let artifacts = ChatArtifacts::new(Arc::new(StubFacts::new(owner_moves.clone())));
    artifacts.bind_artifacts(store.clone(), [0x22; 16]);

    let owner_a = person_owner("user-1");
    let owner_b = person_owner("user-2");
    let project = ProjectId::new("ch_abcdefghij").expect("project");
    let chat = ConversationId::new("00000000-0000-4000-8000-000000000021").expect("conv");

    let artifact_id = write_chat_artifact(
        &store,
        &chat,
        ArtifactOwner {
            owner: owner_a.clone(),
            app: AppNamespace::Nessa,
        },
        "doc.txt",
        4,
        Some(project.clone()),
    )
    .await;

    // Hold the exclusive OwnerMoving write lock before calling owner_changed and leave_project.
    // Neither hook may acquire owners_steady() (read lock), or this would self-deadlock.
    let _owner_moving = owner_moves.write().await;

    tokio::time::timeout(
        Duration::from_secs(2),
        artifacts.owner_changed(&OwnerChanged {
            conversation: chat.clone(),
            to: owner_b.clone(),
            by: actor("user-1", "transfer"),
            moved_at_ms: 300,
        }),
    )
    .await
    .expect("owner_changed must not deadlock while OwnerMoving is held")
    .expect("owner_changed succeeds");

    let moved = store
        .artifact(artifact_id)
        .await
        .expect("read moved")
        .expect("artifact present");
    assert_eq!(moved.owner.owner, owner_b);

    tokio::time::timeout(
        Duration::from_secs(2),
        artifacts.leave_project(&ProjectLeft {
            project_id: project.as_str().to_owned(),
            by: actor("user-2", "leave-project"),
            left_at_ms: 301,
        }),
    )
    .await
    .expect("leave_project must not deadlock while OwnerMoving is held")
    .expect("leave_project succeeds");

    let left = store
        .artifact(artifact_id)
        .await
        .expect("read left")
        .expect("artifact present");
    assert_eq!(left.place, Place::Top);
}

#[tokio::test]
async fn faulted_chat_deleted_recovers_idempotently_on_retry() {
    struct FaultingParts {
        inner: Arc<ChatArtifacts>,
        fail_delete: AtomicBool,
    }

    let owner_moves = Arc::new(RwLock::new(()));
    let store = memory_store();
    let artifacts = Arc::new(ChatArtifacts::new(Arc::new(StubFacts::new(owner_moves))));
    artifacts.bind_artifacts(store.clone(), [0x33; 16]);

    let owner = person_owner("user-1");
    let chat = ConversationId::new("00000000-0000-4000-8000-000000000031").expect("conv");
    let art_id = write_chat_artifact(
        &store,
        &chat,
        ArtifactOwner {
            owner: owner.clone(),
            app: AppNamespace::Nessa,
        },
        "retry.txt",
        5,
        None,
    )
    .await;

    let parts = FaultingParts {
        inner: artifacts.clone(),
        fail_delete: AtomicBool::new(true),
    };
    let event = ChatDeleted {
        conversation: chat,
        owner,
        app: None,
        disposition: ChatDeletionDisposition::DeleteArtifacts,
        by: actor("user-1", "del"),
        requested_at_ms: 400,
    };

    let attempt = async |p: &FaultingParts, e: &ChatDeleted| {
        if p.fail_delete.load(Ordering::SeqCst) {
            return Err(ChatPortError::Unavailable);
        }
        p.inner.chat_deleted(e).await
    };

    assert_eq!(attempt(&parts, &event).await, Err(ChatPortError::Unavailable));
    assert!(
        store.artifact(art_id).await.expect("read").is_some(),
        "artifact stays intact while chat_deleted fails"
    );

    parts.fail_delete.store(false, Ordering::SeqCst);
    assert_eq!(attempt(&parts, &event).await, Ok(()));
    assert!(
        store.artifact(art_id).await.expect("read").is_none(),
        "artifact is removed once chat_deleted succeeds"
    );
    assert_eq!(
        attempt(&parts, &event).await,
        Ok(()),
        "retrying chat_deleted is idempotent"
    );
}
