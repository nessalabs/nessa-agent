use super::*;
use crate::application::ConversationRepository;
use crate::application::{AccessAction, AppArtifactSave, ArtifactKind, ArtifactRevise};
use crate::attachments::{ConversationHolds, RepositoryOwnership};
use crate::domain::{Conversation, ConversationRole};
use nessa_agent_ports::agent_execution::sessions::{ArtifactId, ArtifactSource};
use nessa_artifacts::{
    application::{ArtifactStore, AuditAction},
    domain::CommentText,
};
use nessa_attachments::{
    application::{AttachmentAuditRecord, AttachmentLimits, ConversationOwnership, Ownership},
    domain::Attachment,
    test_support::Fixture as Attachments,
};
use nessa_chat_artifacts::{
    ArtifactReach, ChatArtifacts, CommentAsk, CommentReader, LibraryAsk, LibraryReach,
};

struct Files {
    chats: Chats,
    held: Attachments,
    store: ArtifactStore,
}

fn notes() -> ExtensionAppId {
    ExtensionAppId::new("notes").unwrap()
}

fn in_chat(chat: &ConversationId) -> ArtifactReach {
    ArtifactReach::Chat(chat.clone(), CommentReader::Checked)
}

impl Files {
    fn new() -> Self {
        let credentials = Arc::new(Credentials(Mutex::new(Credential::Gone)));
        let held = Attachments::new(AttachmentLimits::default());
        let fixture = Fixture::holding_under_with_wiring(
            policy(&credentials),
            Arc::new(ConversationHolds::new(held.service.clone(), held.reads())),
            |_, _, wiring| {
                wiring.app_reaches = Some(credentials.clone());
                wiring.app_holdings = Some(credentials.clone());
            },
        );
        let store = fixture.artifact_store.clone();
        Self {
            chats: Chats {
                fixture,
                credentials,
            },
            held,
            store,
        }
    }

    fn service(&self) -> &ConversationService {
        &self.chats.fixture.service
    }

    fn artifacts(&self) -> &ChatArtifacts {
        &self.chats.fixture.artifacts
    }

    fn holds(&self, right: PluginRight) {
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
        self.chat_named(who, project, mode, "Plan.md").await
    }

    async fn chat_named(
        &self,
        who: &str,
        project: Option<&Channel>,
        mode: ConversationApprovalMode,
        name: &str,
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
                    name: name.into(),
                    media_type: "text/markdown".into(),
                    content: b"# Plan\n".to_vec(),
                },
            )
            .await
            .unwrap();
        (chat, saved.id)
    }

    async fn reads(&self, chat: &ConversationId, artifact: &ArtifactId) -> bool {
        self.artifacts()
            .artifact_versions(
                &in_chat(chat),
                &nessa_chat_ports::ChatCaller::from(&caller(APP, "read")),
                artifact,
            )
            .await
            .is_ok()
    }

    async fn comments_on(&self, chat: &ConversationId, artifact: ArtifactId, action: &str) -> bool {
        let who = nessa_chat_ports::ChatCaller::from(&caller(APP, action));
        self.artifacts()
            .write_artifact_comment(
                in_chat(chat),
                who.clone(),
                who,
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
        self.held
            .held
            .hold("org", &chat.to_string(), bytes, "text/markdown");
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
            .map(|written| written.version)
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
        (PluginRight::ArtifactsRead, true, false),
        (PluginRight::ArtifactsChange, true, false),
        (PluginRight::ArtifactsReadEverywhere, true, true),
        (PluginRight::ArtifactsChangeEverywhere, true, true),
        (PluginRight::SessionsChangeEverywhere, false, false),
        (PluginRight::RecordsChange, false, false),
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
    files.holds(PluginRight::ArtifactsChangeEverywhere);
    let stored = ConversationRepository::load(files.chats.fixture.metadata.as_ref(), &id)
        .await
        .unwrap()
        .unwrap();
    let app = caller(APP, "ask");
    let access = files.service().access();
    let organization = app.organization_id.clone();
    let group = nessa_auth_ports::domain::Owner::new(
        organization,
        nessa_auth_ports::domain::OwnerRef::Group(
            nessa_auth_ports::domain::GroupId::new("team").unwrap(),
        ),
    );
    for action in [
        AccessAction::ArtifactRead,
        AccessAction::ArtifactRevise,
        AccessAction::ArtifactDelete,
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
    for (who, place, name) in [
        ("person", Some(&project), "Own.md"),
        ("person", None, "Mine.md"),
        ("someone", None, "Theirs.md"),
    ] {
        files
            .chat_named(who, place, ConversationApprovalMode::Auto, name)
            .await;
    }
    let listed = || async {
        let page = files
            .artifacts()
            .artifact_library(
                &nessa_chat_ports::ChatCaller::from(&caller(APP, "library")),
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
        let mut names: Vec<String> = page
            .rows
            .into_iter()
            .map(|row| row.artifact.name.as_str().to_owned())
            .collect();
        names.sort();
        names
    };
    files.holds(PluginRight::ArtifactsRead);
    assert_eq!(listed().await, ["Own.md"]);
    files.holds(PluginRight::ArtifactsReadEverywhere);
    assert_eq!(listed().await, ["Mine.md", "Own.md"]);
    files.holds(PluginRight::SessionsReadEverywhere);
    assert!(listed().await.is_empty());
}

#[tokio::test]
async fn spec_appright_009_an_app_changes_artifacts_as_far_as_its_right_reaches() {
    let files = Files::new();
    let project = files.chats.project_of(APP).await;
    for (right, changes_own, changes_persons) in [
        (PluginRight::ArtifactsRead, false, false),
        (PluginRight::ArtifactsReadEverywhere, false, false),
        (PluginRight::SessionsChangeEverywhere, false, false),
        (PluginRight::ArtifactsChange, true, false),
        (PluginRight::ArtifactsChangeEverywhere, true, true),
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
                    .artifacts()
                    .delete_artifact(
                        nessa_chat_ports::ChatCaller::from(&caller(APP, "remove")),
                        artifact,
                    )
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
            .artifacts()
            .delete_artifact(
                nessa_chat_ports::ChatCaller::from(&caller(APP, "remove")),
                artifact,
            )
            .await
            .is_err());
    }
}

#[tokio::test]
async fn spec_appright_009_what_an_app_writes_names_the_app_and_its_person() {
    let files = Files::new();
    let (chat, artifact) = files.chat("person", None).await;
    files.holds(PluginRight::ArtifactsChangeEverywhere);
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
        .artifacts()
        .artifact_versions(
            &in_chat(&chat),
            &nessa_chat_ports::ChatCaller::from(&caller("person", "read")),
            &artifact,
        )
        .await
        .unwrap()
        .versions;
    assert_eq!(versions[1].source, ArtifactSource::App { app: notes() });
    assert_eq!(versions[1].author.principal_id(), "person");
    assert_eq!(versions[2].source, ArtifactSource::Person);

    assert!(files.comments_on(&chat, artifact, "comment").await);
    let threads = files
        .artifacts()
        .artifact_comments(
            in_chat(&chat),
            nessa_chat_ports::ChatCaller::from(&caller("person", "read")),
            artifact,
            None,
        )
        .await
        .unwrap()
        .threads;
    assert_eq!(versions[1].author.surface_id(), "app:notes");
    let author = &threads[0].thread.author;
    assert_eq!(author.app(), Some(notes()));
    assert_eq!(author.person, "person");
}

#[tokio::test]
async fn spec_appright_009_a_deletion_names_the_app_and_its_person() {
    let files = Files::new();
    let (_, artifact) = files.chat("person", None).await;
    files.holds(PluginRight::ArtifactsChangeEverywhere);
    files
        .artifacts()
        .delete_artifact(
            nessa_chat_ports::ChatCaller::from(&caller(APP, "remove")),
            artifact,
        )
        .await
        .unwrap();
    let kept = files.store.audit(artifact).await.unwrap();
    let deleted = kept
        .iter()
        .find(|entry| entry.action == AuditAction::Deleted)
        .unwrap();
    assert_eq!(deleted.by.principal_id(), "person");
    assert_eq!(deleted.by.surface_id(), "app:notes");
    assert_eq!(deleted.by.request_id(), "remove");
}

#[tokio::test]
async fn spec_appright_009_a_right_turned_off_stops_a_revision_waiting_its_turn() {
    let files = Files::new();
    let (chat, artifact) = files.chat("person", None).await;
    let next = files.upload(&chat, b"# Plan\n\nnext\n", "person").await;
    files.holds(PluginRight::ArtifactsChangeEverywhere);
    files.held.audit.taken_all();
    let moving = files.service().inner.owner_moves.moving().await;
    let revise = files.revises(APP, &chat, artifact, "revise", (&next, 1));
    tokio::pin!(revise);
    assert!(
        tokio::time::timeout(std::time::Duration::from_millis(500), &mut revise)
            .await
            .is_err(),
        "the revision waits while an owner moves"
    );
    files.chats.now(Credential::Gone);
    drop(moving);
    let revised = tokio::time::timeout(std::time::Duration::from_secs(30), revise)
        .await
        .expect("the revision is answered");
    assert!(revised.is_err());
    assert!(
        files
            .held
            .audit
            .taken_all()
            .iter()
            .any(|record| matches!(record, AttachmentAuditRecord::HoldReleased { .. })),
        "the refused revision's upload is let go of, so it had been admitted once"
    );
    let versions = files
        .artifacts()
        .artifact_versions(
            &in_chat(&chat),
            &nessa_chat_ports::ChatCaller::from(&caller("person", "read")),
            &artifact,
        )
        .await
        .unwrap()
        .versions;
    assert_eq!(versions.len(), 1);
}
