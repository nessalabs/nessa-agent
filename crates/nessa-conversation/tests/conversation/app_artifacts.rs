use super::*;
use crate::application::ConversationRepository;
use crate::application::{
    AccessAction, AppArtifactSave, ArtifactKind, ArtifactListingIndex, ArtifactListingStore,
    ArtifactRevise, CommentAsk, CommentReader, LibraryAsk, LibraryReach, ListedActor,
    ListedArtifact,
};
use crate::attachments::{ConversationHolds, RepositoryOwnership};
use crate::domain::{CommentText, Conversation, ConversationRole};
use crate::infrastructure::{artifact_comments, LocalArtifactListing};
use nessa_attachments::{
    application::{AttachmentAuditRecord, AttachmentLimits, ConversationOwnership, Ownership},
    domain::Attachment,
    test_support::Fixture as Attachments,
};
use nessa_sdk::application::agent_execution::sessions::{ArtifactId, ArtifactSource};

struct Files {
    chats: Chats,
    held: Attachments,
    listing: Arc<LocalArtifactListing>,
    _data: tempfile::TempDir,
}

fn notes() -> ExtensionAppId {
    ExtensionAppId::new("notes").unwrap()
}

impl Files {
    fn new() -> Self {
        let credentials = Arc::new(Credentials(Mutex::new(Credential::Gone)));
        let held = Attachments::new(AttachmentLimits::default());
        let fixture = Fixture::holding_under(
            policy(&credentials),
            Arc::new(ConversationHolds::new(held.service.clone(), held.reads())),
        );
        fixture.service.bind_app_reaches(credentials.clone());
        fixture.service.bind_app_holdings(credentials.clone());
        let data = tempfile::tempdir().unwrap();
        let root = data.path().join("private");
        nessa_local_storage::create_directory(&root).unwrap();
        fixture.service.bind_artifact_comments(Arc::new(
            artifact_comments::SqlArtifactComments::new(
                nessa_sql::SqlStore::sqlite(
                    &root.join("comments.sqlite3"),
                    artifact_comments::SCHEMA,
                    nessa_sql::Epoch::new(1).unwrap(),
                )
                .unwrap(),
            ),
        ));
        let listing = Arc::new(LocalArtifactListing::open(&root.join("listing.sqlite3")).unwrap());
        fixture
            .service
            .bind_artifact_listing(ArtifactListingIndex::new(
                listing.clone(),
                Box::new(|| false),
            ));
        Self {
            chats: Chats {
                fixture,
                credentials,
            },
            held,
            listing,
            _data: data,
        }
    }

    fn service(&self) -> &ConversationService {
        &self.chats.fixture.service
    }

    fn holds(&self, right: AppRight) {
        self.chats.now(Credential::Live(AppRights::new(right, &[])));
    }

    async fn chat(&self, who: &str, project: Option<&Channel>) -> (ConversationId, ArtifactId) {
        self.chat_at(who, project, ConversationApprovalMode::Auto)
            .await
    }

    async fn chat_at(
        &self,
        who: &str,
        project: Option<&Channel>,
        mode: ConversationApprovalMode,
    ) -> (ConversationId, ArtifactId) {
        let chat = self.chats.started(who, project, mode).await.unwrap();
        self.held.ownership.give(&chat.to_string(), "org", who);
        let saved = self
            .service()
            .save_for_app(
                chat.clone(),
                caller(who, "publish"),
                AppArtifactSave {
                    app: notes(),
                    person: PrincipalId::new(who).unwrap(),
                    name: "Plan.md".into(),
                    media_type: "text/markdown".into(),
                    content: b"# Plan\n".to_vec(),
                },
            )
            .await
            .unwrap();
        (chat, saved.id)
    }

    async fn reads(&self, chat: &ConversationId, artifact: &ArtifactId) -> bool {
        self.service()
            .artifact_versions(chat, &caller(APP, "read"), CommentReader::Checked, artifact)
            .await
            .is_ok()
    }

    async fn comments_on(&self, chat: &ConversationId, artifact: ArtifactId, action: &str) -> bool {
        self.service()
            .write_artifact_comment(
                chat.clone(),
                caller(APP, action),
                caller(APP, action),
                artifact,
                CommentAsk::Thread {
                    version: 1,
                    anchor: None,
                    text: CommentText::new("Say more.").unwrap(),
                },
            )
            .await
            .is_ok()
    }

    async fn upload(&self, chat: &ConversationId, bytes: &[u8], owner: &str) -> Attachment {
        self.held.ownership.give(&chat.to_string(), "org", "owner");
        let stored = self
            .held
            .upload(&chat.to_string(), bytes, "text/markdown")
            .await;
        self.held.ownership.give(&chat.to_string(), "org", owner);
        stored
    }

    async fn revises(
        &self,
        who: &str,
        chat: &ConversationId,
        artifact: ArtifactId,
        action: &str,
        (upload, base): (&Attachment, u32),
    ) -> Result<u32, ConversationError> {
        self.service()
            .revise(
                chat.clone(),
                caller(who, action),
                ArtifactRevise {
                    artifact,
                    base_version: base,
                    digest: upload.digest().to_string(),
                    size: upload.size(),
                    replace: false,
                },
            )
            .await
            .map(|written| written.recorded.version)
    }

    async fn keeps(&self, chat: &ConversationId) -> bool {
        let owned = RepositoryOwnership::new(
            self.chats.fixture.metadata.clone(),
            policy(&self.chats.credentials),
            AccessAction::AttachmentKeep,
        );
        let app = caller(APP, "upload");
        matches!(
            owned
                .owns(&app.organization_id, &app.principal_id, chat)
                .await,
            Ok(Ownership::Owned(_))
        )
    }
}

#[tokio::test]
async fn spec_appright_008_an_app_reads_artifacts_as_far_as_its_right_reaches() {
    let files = Files::new();
    let project = files.chats.project_of(APP).await;
    let (own, in_own) = files.chat("person", Some(&project)).await;
    let (persons, in_persons) = files.chat("person", None).await;
    let (others, in_others) = files.chat("someone", None).await;
    for (right, reads_own, reads_persons) in [
        (AppRight::ArtifactsRead, true, false),
        (AppRight::ArtifactsChange, true, false),
        (AppRight::ArtifactsReadEverywhere, true, true),
        (AppRight::ArtifactsChangeEverywhere, true, true),
        (AppRight::ChatsChangeEverywhere, false, false),
        (AppRight::RecordsChange, false, false),
    ] {
        files.holds(right);
        assert_eq!(files.reads(&own, &in_own).await, reads_own, "{right:?}");
        assert_eq!(
            files.reads(&persons, &in_persons).await,
            reads_persons,
            "{right:?}"
        );
        assert!(!files.reads(&others, &in_others).await, "{right:?}");
    }
    for ended in [Credential::Gone, Credential::Unreadable] {
        files.chats.now(ended);
        assert!(!files.reads(&own, &in_own).await);
        assert!(!files.reads(&persons, &in_persons).await);
    }
}

#[tokio::test]
async fn spec_appright_008_no_right_reaches_a_groups_or_the_decision_helpers_chat() {
    let files = Files::new();
    let project = files.chats.project_of(APP).await;
    let (id, _) = files.chat("person", Some(&project)).await;
    files.holds(AppRight::ArtifactsChangeEverywhere);
    let stored = ConversationRepository::load(files.chats.fixture.metadata.as_ref(), &id)
        .await
        .unwrap()
        .unwrap();
    let app = caller(APP, "ask");
    let access = files.service().access();
    let organization = app.organization_id.clone();
    let group = nessa_auth::domain::Owner::new(
        organization,
        nessa_auth::domain::OwnerRef::Group(nessa_auth::domain::GroupId::new("team").unwrap()),
    );
    for action in [
        AccessAction::ArtifactRead,
        AccessAction::ArtifactRevise,
        AccessAction::ArtifactUnpublish,
        AccessAction::ArtifactComment,
        AccessAction::AttachmentKeep,
    ] {
        let admits = |record: &Conversation| {
            access
                .admit_to(action, record, &app.organization_id, &app.principal_id)
                .is_ok()
        };
        assert!(admits(&stored), "{action:?}");
        assert!(
            !admits(&stored.clone().transferred_to(group.clone())),
            "{action:?}"
        );
        assert!(
            !admits(&stored.clone().with_role(ConversationRole::DecisionHelper)),
            "{action:?}"
        );
    }
}

#[tokio::test]
async fn spec_appright_008_an_apps_library_holds_only_the_chats_it_reads() {
    let files = Files::new();
    let project = files.chats.project_of(APP).await;
    let mut chats = Vec::new();
    for (who, place, name) in [
        ("person", Some(&project), "Own.md"),
        ("person", None, "Mine.md"),
        ("someone", None, "Theirs.md"),
    ] {
        let (chat, artifact) = files.chat(who, place).await;
        let token = files.listing.owe(&chat.to_string()).await.unwrap();
        files
            .listing
            .replace(
                &chat.to_string(),
                vec![ListedArtifact {
                    artifact: artifact.to_string(),
                    name: name.into(),
                    name_folded: name.to_lowercase(),
                    media_type: "text/markdown".into(),
                    size: 7,
                    version: 1,
                    digest: format!("sha256:{}", "a".repeat(64)),
                    recorded_at_ms: 7,
                    actor: ListedActor::Agent,
                    app: None,
                    turn: None,
                }],
                token,
            )
            .await
            .unwrap();
        chats.push(chat);
    }
    let listed = || async {
        let page = files
            .service()
            .artifact_library(
                &caller(APP, "library"),
                LibraryAsk {
                    limit: 10,
                    ..LibraryAsk::default()
                },
            )
            .await
            .unwrap();
        assert!(page.rows.iter().all(|row| row.reach == LibraryReach::Own));
        assert_eq!(
            page.kinds.unwrap_or_default(),
            if page.rows.is_empty() {
                Vec::new()
            } else {
                vec![ArtifactKind::Document]
            }
        );
        let mut names: Vec<String> = page.rows.into_iter().map(|row| row.artifact.name).collect();
        names.sort();
        names
    };
    files.holds(AppRight::ArtifactsRead);
    assert_eq!(listed().await, ["Own.md"]);
    files.holds(AppRight::ArtifactsReadEverywhere);
    assert_eq!(listed().await, ["Mine.md", "Own.md"]);
    files.holds(AppRight::ChatsReadEverywhere);
    assert!(listed().await.is_empty());
}

#[tokio::test]
async fn spec_appright_009_an_app_changes_artifacts_as_far_as_its_right_reaches() {
    let files = Files::new();
    let project = files.chats.project_of(APP).await;
    for (right, changes_own, changes_persons) in [
        (AppRight::ArtifactsRead, false, false),
        (AppRight::ArtifactsReadEverywhere, false, false),
        (AppRight::ChatsChangeEverywhere, false, false),
        (AppRight::ArtifactsChange, true, false),
        (AppRight::ArtifactsChangeEverywhere, true, true),
    ] {
        for (place, changes) in [(Some(&project), changes_own), (None, changes_persons)] {
            let (chat, artifact) = files
                .chat_at("person", place, ConversationApprovalMode::Full)
                .await;
            let next = files.upload(&chat, b"# Plan\n\nnext\n", "person").await;
            files.holds(right);
            assert_eq!(files.keeps(&chat).await, changes, "{right:?}");
            assert_eq!(
                files.comments_on(&chat, artifact, "comment").await,
                changes,
                "{right:?}"
            );
            assert_eq!(
                files
                    .revises(APP, &chat, artifact, "revise", (&next, 1))
                    .await
                    .is_ok(),
                changes,
                "{right:?}"
            );
            assert_eq!(
                files
                    .service()
                    .unpublish(chat.clone(), caller(APP, "remove"), artifact)
                    .await
                    .is_ok(),
                changes,
                "{right:?}"
            );
        }
        let (others, artifact) = files.chat("someone", None).await;
        files.holds(right);
        assert!(!files.keeps(&others).await);
        assert!(!files.comments_on(&others, artifact, "comment").await);
        assert!(files
            .service()
            .unpublish(others, caller(APP, "remove"), artifact)
            .await
            .is_err());
    }
}

#[tokio::test]
async fn spec_appright_009_what_an_app_writes_names_the_app_and_its_person() {
    let files = Files::new();
    let (chat, artifact) = files.chat("person", None).await;
    files.holds(AppRight::ArtifactsChangeEverywhere);
    let apps = files.upload(&chat, b"# Plan\n\napp\n", "person").await;
    for _retried in 0..2 {
        assert_eq!(
            files
                .revises(APP, &chat, artifact, "same", (&apps, 1))
                .await
                .unwrap(),
            2
        );
    }
    let mine = files.upload(&chat, b"# Plan\n\nmine\n", "person").await;
    assert_eq!(
        files
            .revises("person", &chat, artifact, "same", (&mine, 2))
            .await
            .unwrap(),
        3,
        "the person's request is not the app's, though it is named the same"
    );
    let tasks = files.upload(&chat, b"# Plan\n\ntasks\n", "person").await;
    assert_eq!(
        files
            .revises("app:person:tasks", &chat, artifact, "same", (&tasks, 3))
            .await
            .unwrap(),
        4,
        "nor another app's"
    );
    let versions = files
        .service()
        .artifact_versions(
            &chat,
            &caller("person", "read"),
            CommentReader::Checked,
            &artifact,
        )
        .await
        .unwrap()
        .versions;
    assert_eq!(versions[1].source, ArtifactSource::App { app: notes() });
    assert_eq!(versions[1].actor.principal_id(), "person");
    assert_eq!(versions[2].source, ArtifactSource::Person);

    assert!(files.comments_on(&chat, artifact, "comment").await);
    let threads = files
        .service()
        .artifact_comments(
            chat,
            caller("person", "read"),
            CommentReader::Checked,
            artifact,
            None,
        )
        .await
        .unwrap()
        .threads;
    assert_eq!(versions[1].actor.surface_id(), "app:notes");
    let author = &threads[0].thread.author;
    assert_eq!(author.app(), Some(notes()));
    assert_eq!(author.person, "person");
}

#[tokio::test]
async fn spec_appright_009_a_deletion_names_the_app_and_its_person() {
    let files = Files::new();
    let (chat, artifact) = files.chat("person", None).await;
    let next = files.upload(&chat, b"# Plan\n\nnext\n", "person").await;
    files.holds(AppRight::ArtifactsChangeEverywhere);
    files
        .revises(APP, &chat, artifact, "revise", (&next, 1))
        .await
        .unwrap();
    files.held.audit.taken_all();
    files
        .service()
        .unpublish(chat, caller(APP, "remove"), artifact)
        .await
        .unwrap();
    let released: Vec<_> = files
        .held
        .audit
        .taken_all()
        .into_iter()
        .filter_map(|record| match record {
            AttachmentAuditRecord::HoldReleased { release, .. } => Some(release.caller),
            _ => None,
        })
        .collect();
    assert!(!released.is_empty());
    for by in released {
        assert_eq!(by.principal_id().as_str(), "person");
        assert_eq!(by.surface_id(), "app:notes");
        assert_eq!(by.action_id(), "remove");
    }
}

#[tokio::test]
async fn spec_appright_009_a_right_turned_off_stops_a_revision_waiting_its_turn() {
    let files = Files::new();
    let (chat, artifact) = files.chat("person", None).await;
    let next = files.upload(&chat, b"# Plan\n\nnext\n", "person").await;
    files.holds(AppRight::ArtifactsChangeEverywhere);
    files.held.audit.taken_all();
    let slot = files.service().inner.records.publishes().lock(&chat).await;
    let revise = files.revises(APP, &chat, artifact, "revise", (&next, 1));
    let turn_off = async {
        let publishes = files.service().inner.records.publishes();
        while publishes.holders_and_waiters(&chat) < 2 {
            tokio::task::yield_now().await;
        }
        files.chats.now(Credential::Gone);
        drop(slot);
    };
    let (revised, ()) = tokio::time::timeout(std::time::Duration::from_secs(30), async {
        tokio::join!(revise, turn_off)
    })
    .await
    .expect("the revision reaches the slot");
    assert!(revised.is_err());
    assert!(
        files
            .held
            .audit
            .taken_all()
            .iter()
            .any(|record| matches!(record, AttachmentAuditRecord::HoldReleased { .. })),
        "the refused revision's upload is let go of, so it had reached the slot"
    );
    let versions = files
        .service()
        .artifact_versions(
            &chat,
            &caller("person", "read"),
            CommentReader::Checked,
            &artifact,
        )
        .await
        .unwrap()
        .versions;
    assert_eq!(versions.len(), 1);
}
