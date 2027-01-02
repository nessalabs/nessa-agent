use super::*;
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_artifacts::application::{ArtifactStore, LinkedArtifact};
use nessa_attachments::application::AttachmentLimits;
use nessa_attachments::test_support::Fixture as Attachments;
use nessa_chat_artifacts::{ChatAgentSource, ChatArtifacts};
use nessa_chat_ports::ChatCaller;
use nessa_conversation::attachments::ConversationHolds;
use nessa_conversation_stores::conversation_test_support::{
    artifact_store_wiring, memory_chat_artifacts_wiring, BuiltArtifacts,
};
use nessa_conversation_stores::infrastructure::LocalFolderFiles;
use nessa_view_timers::{application::ViewTimers, test_support::HandClock};
use nessa_view_timers_store::SqlViewTimers;
use sha2::{Digest, Sha256};
use std::fs;

fn chat_caller(action: &str) -> ChatCaller {
    ChatCaller::from(&caller(action))
}

fn chat_source(source: nessa_conversation::application::AgentToolSource) -> ChatAgentSource {
    let caller = source.caller();
    ChatAgentSource {
        caller: ChatCaller::from(&caller),
        conversation: source.conversation().clone(),
        execution: source.execution_id().clone(),
        lease: source.lease_id().clone(),
        asked_of: source.asked_of().clone(),
    }
}

struct Published {
    service: ConversationService,
    artifacts: Arc<ChatArtifacts>,
    provider: Arc<ProviderFactory>,
    attachments: Attachments,
    audit: Arc<Audit>,
    folder: tempfile::TempDir,
    source: ConversationId,
    metadata: Arc<LocalConversationStore>,
    store: ArtifactStore,
    timers: Arc<ViewTimers>,
    timer_clock: Arc<HandClock>,
    _data: tempfile::TempDir,
}

async fn published() -> Published {
    published_over(memory_chat_artifacts_wiring).await
}

async fn published_with_pages(
    pages: Arc<dyn nessa_conversation::application::AgentPages>,
) -> Published {
    published_over_with(memory_chat_artifacts_wiring, Some(pages)).await
}

struct Erased;

impl nessa_conversation::application::ProviderSessionEraser for Erased {
    fn erase(
        &self,
        _: nessa_agent_domain::agent_execution::sessions::ExecutionSessionId,
    ) -> nessa_conversation::application::ConversationFuture<
        '_,
        nessa_conversation::domain::ProviderSessionErasure,
    > {
        Box::pin(async { Ok(nessa_conversation::domain::ProviderSessionErasure::Deleted) })
    }
    fn cleanup_outstanding(&self) -> bool {
        false
    }
}

struct RunningClock;

impl nessa_auth_ports::application::ports::Clock for RunningClock {
    fn unix_milliseconds(&self) -> u64 {
        nessa_timer::clock::wall_now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis()
            .try_into()
            .unwrap()
    }
}

async fn published_over(
    build: impl FnOnce() -> (
        ArtifactStore,
        nessa_conversation::application::ChatPartsWiring,
        BuiltArtifacts,
    ),
) -> Published {
    published_over_with(build, None).await
}

async fn published_over_with(
    build: impl FnOnce() -> (
        ArtifactStore,
        nessa_conversation::application::ChatPartsWiring,
        BuiltArtifacts,
    ),
    agent_pages: Option<Arc<dyn nessa_conversation::application::AgentPages>>,
) -> Published {
    let data = tempfile::tempdir().unwrap();
    let root = data.path().join("data");
    let folder = tempfile::tempdir().unwrap();
    let provider = Arc::new(ProviderFactory::default());
    let attachments = Attachments::new(AttachmentLimits::default());
    nessa_local_storage::create_directory(&root).unwrap();
    let storage = Arc::new(RecordStorage::new(root.join("records")).unwrap());
    let metadata = Arc::new(
        LocalConversationStore::open(&root.join("metadata.sqlite3"))
            .unwrap()
            .with_access_policy(
                nessa_conversation_stores::conversation_test_support::access_policy(),
            ),
    );
    let mut provider_sessions = ProviderSessionErasers::default();
    provider_sessions.register(nessa_types::agents::AgentId::CODEX, Arc::new(Erased));
    provider_sessions.register(nessa_types::agents::AgentId::CLAUDE, Arc::new(Erased));
    let audit = Arc::new(Audit::default());
    let (store, chat_parts, built_artifacts) = build();
    let timer_clock = Arc::new(HandClock::default());
    let timers = ViewTimers::new(
        Arc::new(SqlViewTimers::open(&root.join("view-timers.sqlite3")).unwrap()),
        timer_clock.clone(),
    );
    let keeps = timers.clone();
    tokio::spawn(async move { keeps.keep_time().await });
    let service = ConversationService::with_wiring(
        ConversationDependencies {
            input_files: None,
            access_policy: nessa_conversation_stores::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(provider.clone()))),
            storage: storage.clone(),
            metadata: metadata.clone(),
            mode_audit: Arc::new(AcceptingModeAudit),
            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: Some(Arc::new(ConversationHolds::new(
                attachments.service.clone(),
                attachments.reads(),
            ))),
            summaries: metadata.clone(),
            listing: metadata.clone(),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions,
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(RuntimeMessageCommitClock::new()),
            clock: Arc::new(RunningClock),
            environment: nessa_conversation_stores::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        Some(folder.path().to_string_lossy().into_owned()),
        nessa_conversation::application::ConversationWiring {
            folder_files: Some(Arc::new(LocalFolderFiles)),
            agent_tool_audit: Some(audit.clone()),
            chat_parts: Some(chat_parts),
            agent_pages,
            cards: nessa_conversation::application::CardsWiring::new(Some(timers.clone()), None),
            ..nessa_conversation::application::ConversationWiring::default()
        },
    )
    .unwrap();
    let artifacts = built_artifacts.get();
    artifacts.bind_folder_files(Arc::new(LocalFolderFiles));
    let source = id();
    attachments
        .ownership
        .give(&source.to_string(), "org", "person");
    opened(&service, &provider, &source).await;
    Published {
        service,
        artifacts,
        provider,
        attachments,
        audit,
        folder,
        source,
        metadata,
        store,
        timers,
        timer_clock,
        _data: data,
    }
}

struct Tools {
    client: McpClient,
    _grants: ConversationGrants,
    _grant: nessa_acp::sessions::StandInGrant,
}

impl Tools {
    async fn call(&mut self, tool: &str, arguments: Value) -> Value {
        self.client.call(tool, arguments).await
    }
}

async fn client(fixture: &Published) -> Tools {
    let tools = ConversationTools::new(std::sync::Arc::new(
        nessa_types::agents::AgentRegistry::compiled(),
    ));
    tools.attach(fixture.service.clone());
    tools.attach_artifacts(fixture.artifacts.clone());
    let servers = McpServers::new(Vec::new(), Arc::new(RuntimeClock::new())).unwrap();
    let grants = ConversationGrants::new(Arc::new(OsTokens));
    let grant = grants.grant(&SessionId::new(fixture.source.to_string()).unwrap());
    let key = ConfigurationKey::new([9; 32]);
    let digest = built_in_digest(&key, tools.as_ref());
    let relay = Arc::new(Relay::new(Arc::new(servers), grants.clone(), key).with_built_in(tools));
    let (client, _serving) =
        McpClient::connect(relay, digest, grant.environment()[0].1.clone()).await;
    Tools {
        client,
        _grants: grants,
        _grant: grant,
    }
}

async fn linked(fixture: &Published) -> Vec<LinkedArtifact> {
    fixture.store.in_chat(fixture.source.clone()).await.unwrap()
}

async fn outputs(fixture: &Published) -> Vec<(String, String)> {
    linked(fixture)
        .await
        .into_iter()
        .map(|linked| {
            (
                linked.artifact.name.as_str().to_owned(),
                linked.artifact.newest.file.digest().to_string(),
            )
        })
        .collect()
}

async fn kept(fixture: &Published, artifact: &Value, version: u32) -> Vec<u8> {
    let artifact = ArtifactId::parse(artifact.as_str().unwrap()).unwrap();
    let (_, bytes) = fixture
        .store
        .read(artifact, version, 0, 1024)
        .await
        .unwrap();
    bytes
}

fn digest(bytes: &[u8]) -> String {
    format!("sha256:{}", hex(&Sha256::digest(bytes)))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn refused(answer: &Value) -> &str {
    assert_eq!(answer["isError"], true, "{answer}");
    answer["structuredContent"]["error"].as_str().unwrap()
}

#[cfg(unix)]
#[tokio::test]
async fn a_published_file_shows_in_outputs_and_the_same_name_again_replaces_it() {
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    fs::create_dir(fixture.folder.path().join("out")).unwrap();
    let plan = fixture.folder.path().join("out/plan.txt");

    fs::write(&plan, b"# Plan v1\n").unwrap();
    let first = tools
        .call("publish_file", json!({"path": "out/plan.txt"}))
        .await;
    assert_eq!(first["isError"], false, "{first}");
    assert_eq!(first["structuredContent"]["name"], "plan.txt");
    assert_eq!(first["structuredContent"]["mediaType"], "text/plain");
    assert_eq!(first["structuredContent"]["digest"], digest(b"# Plan v1\n"));
    assert_eq!(
        outputs(&fixture).await,
        [("plan.txt".to_owned(), digest(b"# Plan v1\n"))]
    );
    {
        let records = fixture.audit.records.lock().unwrap();
        assert_eq!(records.last().unwrap().tool, "publish_file");
        assert!(records.last().unwrap().allowed);
        assert_eq!(records.last().unwrap().policies, ["owner.publish_file"]);
    }

    fs::write(&plan, b"# Plan v2\n").unwrap();
    let second = tools
        .call("publish_file", json!({"path": "out/plan.txt"}))
        .await;
    assert_eq!(structured(&second)["version"], 2);
    assert_eq!(
        outputs(&fixture).await,
        [("plan.txt".to_owned(), digest(b"# Plan v2\n"))]
    );

    fs::write(&plan, b"# Plan v1\n").unwrap();
    let third = tools
        .call("publish_file", json!({"path": "out/plan.txt"}))
        .await;
    assert_eq!(structured(&third)["version"], 3);
    assert_eq!(
        outputs(&fixture).await,
        [("plan.txt".to_owned(), digest(b"# Plan v1\n"))]
    );

    let renamed = tools
        .call(
            "publish_file",
            json!({"path": plan.to_str().unwrap(), "name": "Plan.md"}),
        )
        .await;
    assert_eq!(
        renamed["structuredContent"]["mediaType"], "text/plain",
        "{renamed}"
    );
    let declared = tools
        .call(
            "publish_file",
            json!({"path": "out/plan.txt", "mediaType": "text/markdown"}),
        )
        .await;
    assert_eq!(refused(&declared), "invalid_request", "{declared}");
    assert_eq!(
        outputs(&fixture).await,
        [
            ("plan.txt".to_owned(), digest(b"# Plan v1\n")),
            ("Plan.md".to_owned(), digest(b"# Plan v1\n")),
        ]
    );
    let id = &structured(&first)["artifactId"];
    assert_eq!(kept(&fixture, id, 1).await, b"# Plan v1\n");
    assert_eq!(kept(&fixture, id, 2).await, b"# Plan v2\n");
    let _ = release.send(());
}

#[cfg(unix)]
#[tokio::test]
async fn a_file_outside_the_folder_too_large_or_missing_is_refused_and_nothing_is_kept() {
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret.txt"), b"secret").unwrap();
    std::os::unix::fs::symlink(
        outside.path().join("secret.txt"),
        fixture.folder.path().join("leak.txt"),
    )
    .unwrap();
    let big = fs::File::create(fixture.folder.path().join("big.bin")).unwrap();
    big.set_len(64 * 1024 * 1024 + 1).unwrap();

    for (path, code) in [
        (
            outside
                .path()
                .join("secret.txt")
                .to_str()
                .unwrap()
                .to_owned(),
            "outside_folder",
        ),
        ("leak.txt".to_owned(), "outside_folder"),
        ("big.bin".to_owned(), "too_large"),
        ("missing.md".to_owned(), "not_found"),
        (".".to_owned(), "not_a_file"),
    ] {
        let answer = tools.call("publish_file", json!({"path": path})).await;
        assert_eq!(refused(&answer), code, "{path}");
    }
    fs::write(fixture.folder.path().join("ok.txt"), b"ok").unwrap();
    let bad_name = tools
        .call("publish_file", json!({"path": "ok.txt", "name": "a/b"}))
        .await;
    assert_eq!(refused(&bad_name), "invalid_name");
    assert!(outputs(&fixture).await.is_empty());
    let _ = release.send(());
}

#[cfg(unix)]
#[tokio::test]
async fn a_publish_with_no_running_turn_is_not_admitted() {
    let fixture = published().await;
    let mut tools = client(&fixture).await;
    fs::write(fixture.folder.path().join("ok.txt"), b"ok").unwrap();
    let answer = tools.call("publish_file", json!({"path": "ok.txt"})).await;
    assert_eq!(answer["isError"], true, "{answer}");
    assert!(outputs(&fixture).await.is_empty());
}

#[cfg(unix)]
#[tokio::test]
async fn a_deleted_output_is_gone_and_its_name_starts_a_new_artifact() {
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    fs::write(fixture.folder.path().join("page.html"), b"<p>one</p>").unwrap();
    let first = tools
        .call("publish_file", json!({"path": "page.html"}))
        .await;
    assert_eq!(first["isError"], false, "{first}");
    let artifact =
        ArtifactId::parse(first["structuredContent"]["artifactId"].as_str().unwrap()).unwrap();
    fixture
        .artifacts
        .delete_artifact(chat_caller("write"), artifact)
        .await
        .unwrap();
    assert!(outputs(&fixture).await.is_empty());
    assert!(fixture.store.artifact(artifact).await.unwrap().is_none());

    let again = tools
        .call("publish_file", json!({"path": "page.html"}))
        .await;
    assert_eq!(again["isError"], false, "{again}");
    assert_ne!(
        again["structuredContent"]["artifactId"], first["structuredContent"]["artifactId"],
        "a deleted artifact's id is never reused"
    );
    assert_eq!(again["structuredContent"]["version"], 1);
    assert_eq!(
        outputs(&fixture).await,
        [("page.html".to_owned(), digest(b"<p>one</p>"))]
    );
    fs::write(fixture.folder.path().join("page.html"), b"<p>two</p>").unwrap();
    let next = tools
        .call(
            "publish_file",
            json!({
                "path": "page.html",
                "artifactId": again["structuredContent"]["artifactId"],
                "baseVersion": 1,
                "replace": true,
            }),
        )
        .await;
    assert_eq!(
        next["structuredContent"]["artifactId"],
        again["structuredContent"]["artifactId"]
    );
    assert_eq!(next["structuredContent"]["version"], 2);
    assert!(matches!(
        fixture
            .artifacts
            .delete_artifact(chat_caller("write-again"), artifact)
            .await,
        Err(nessa_chat_ports::ChatPortError::ArtifactNotFound)
    ));
    let _ = release.send(());
}

fn structured(answer: &Value) -> &Value {
    assert_eq!(answer["isError"], false, "{answer}");
    &answer["structuredContent"]
}

#[cfg(unix)]
#[tokio::test]
async fn a_document_is_replaced_only_from_its_newest_version_and_by_saying_so() {
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    let plan = fixture.folder.path().join("plan.md");
    fs::write(&plan, b"# Plan\n\nOne.\n").unwrap();
    let first = tools.call("publish_file", json!({"path": "plan.md"})).await;
    let id = structured(&first)["artifactId"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(structured(&first)["version"], 1);

    fs::write(&plan, b"# Plan\n\nTwo.\n").unwrap();
    let bare = tools.call("publish_file", json!({"path": "plan.md"})).await;
    assert_eq!(refused(&bare), "replace_required");
    let unsaid = tools
        .call(
            "publish_file",
            json!({"path": "plan.md", "artifactId": id, "baseVersion": 1}),
        )
        .await;
    assert_eq!(refused(&unsaid), "replace_required");
    let stale = tools
        .call(
            "publish_file",
            json!({"path": "plan.md", "artifactId": id, "baseVersion": 2, "replace": true}),
        )
        .await;
    assert_eq!(refused(&stale), "stale_version");
    let replaced = tools
        .call(
            "publish_file",
            json!({"path": "plan.md", "artifactId": id, "baseVersion": 1, "replace": true}),
        )
        .await;
    assert_eq!(structured(&replaced)["artifactId"], id.as_str());
    assert_eq!(structured(&replaced)["version"], 2);
    let newest = linked(&fixture).await.remove(0).artifact.newest;
    assert_eq!(newest.replaced.as_ref().unwrap().overridden(), &[1]);

    fs::write(
        fixture.folder.path().join("draft.md"),
        b"# Plan\n\nThree.\n",
    )
    .unwrap();
    let renamed = tools
        .call(
            "publish_file",
            json!({"path": "draft.md", "artifactId": id, "baseVersion": 2, "replace": true}),
        )
        .await;
    assert_eq!(structured(&renamed)["version"], 3);
    assert_eq!(structured(&renamed)["name"], "plan.md");
    let _ = release.send(());
}

#[cfg(unix)]
#[tokio::test]
async fn an_edit_patches_the_newest_version_of_a_document() {
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    fs::write(
        fixture.folder.path().join("plan.md"),
        b"# Plan\n\nOne.\n\nTwo.\n",
    )
    .unwrap();
    let first = tools.call("publish_file", json!({"path": "plan.md"})).await;
    let id = structured(&first)["artifactId"]
        .as_str()
        .unwrap()
        .to_owned();

    let patched = tools
        .call(
            "edit_artifact",
            json!({"artifactId": id, "edits": [{"old": "Two.", "new": "Two, said the agent."}]}),
        )
        .await;
    assert_eq!(structured(&patched)["version"], 2);
    assert_eq!(
        outputs(&fixture).await,
        [(
            "plan.md".to_owned(),
            digest(b"# Plan\n\nOne.\n\nTwo, said the agent.\n")
        )]
    );
    let missing = tools
        .call(
            "edit_artifact",
            json!({"artifactId": id, "edits": [{"old": "Three.", "new": "Four."}]}),
        )
        .await;
    assert_eq!(refused(&missing), "edit_not_found");
    let twice = tools
        .call(
            "edit_artifact",
            json!({"artifactId": id, "edits": [{"old": "\n\n", "new": "\n"}]}),
        )
        .await;
    assert_eq!(refused(&twice), "edit_ambiguous");
    let gone = tools
        .call(
            "edit_artifact",
            json!({"artifactId": "0".repeat(32), "edits": [{"old": "a", "new": "b"}]}),
        )
        .await;
    assert_eq!(refused(&gone), "artifact_not_found");

    fs::write(fixture.folder.path().join("shot.png"), b"png").unwrap();
    let image = tools
        .call("publish_file", json!({"path": "shot.png"}))
        .await;
    let image_id = structured(&image)["artifactId"]
        .as_str()
        .unwrap()
        .to_owned();
    let plain = tools
        .call(
            "edit_artifact",
            json!({"artifactId": image_id, "edits": [{"old": "png", "new": "gif"}]}),
        )
        .await;
    assert_eq!(refused(&plain), "not_a_document");
    let _ = release.send(());
}

#[cfg(unix)]
#[tokio::test]
async fn spec_livedoc_017_a_document_keeps_its_type() {
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    fs::write(fixture.folder.path().join("plan.md"), b"# Plan\n").unwrap();
    fs::write(fixture.folder.path().join("plan.html"), b"<p>Plan</p>\n").unwrap();
    let first = tools.call("publish_file", json!({"path": "plan.md"})).await;
    let id = structured(&first)["artifactId"]
        .as_str()
        .unwrap()
        .to_owned();
    let over = json!({"path": "plan.html", "artifactId": id, "baseVersion": 1, "replace": true});
    let page = tools.call("publish_file", over).await;
    assert_eq!(refused(&page), "not_a_document");
    fs::write(fixture.folder.path().join("old.md"), b"caf\xe9").unwrap();
    let garbled = tools.call("publish_file", json!({"path": "old.md"})).await;
    assert_eq!(refused(&garbled), "not_a_document");
    assert_eq!(
        outputs(&fixture).await,
        [("plan.md".to_owned(), digest(b"# Plan\n"))]
    );
    let _ = release.send(());
}

#[cfg(unix)]
#[tokio::test]
async fn spec_livedoc_017_an_agents_answer_after_its_lease() {
    use nessa_agent_domain::agent_execution::leases::LeaseId;
    use nessa_chat_artifacts::{EditArtifactError, PublishFileError, PublishOver};
    use nessa_conversation::application::AgentToolSource;
    use nessa_docs_core::edits::TextEdit;
    let fixture = published().await;
    let service = &fixture.service;
    let artifacts = &fixture.artifacts;
    let release = hold_turn(service, &fixture.provider, &fixture.source, "turn").await;
    fs::write(fixture.folder.path().join("plan.md"), b"one").unwrap();
    let call = |action| admitted_publish(service, &fixture.source, action);
    let first = artifacts.publish_file(chat_source(call("first").await), "plan.md", None, None);
    let artifact = first.await.unwrap().written.id;
    let edit = |source: AgentToolSource, new: &str| {
        let edit = TextEdit {
            old: "one".into(),
            new: new.into(),
        };
        artifacts.edit_artifact(chat_source(source), artifact, vec![edit], None)
    };
    let whole = |source: AgentToolSource| {
        let over = PublishOver {
            artifact,
            base_version: 2,
            replace: true,
        };
        artifacts.publish_file(chat_source(source), "plan.md", None, Some(over))
    };
    assert_eq!(edit(call("edit").await, "two").await.unwrap().version, 2);
    let replaced = whole(call("whole").await).await.unwrap();
    assert_eq!(replaced.written.version, 3);

    let after_its_lease = async |action| {
        let mut source = call(action).await;
        source.test_set_lease(LeaseId::new("ended").unwrap());
        source
    };
    assert_eq!(
        edit(after_its_lease("edit").await, "two")
            .await
            .unwrap()
            .version,
        2
    );
    let replaced = whole(after_its_lease("whole").await).await.unwrap();
    assert_eq!(replaced.written.version, 3);
    assert!(matches!(
        edit(after_its_lease("late").await, "three").await,
        Err(EditArtifactError::Publish(PublishFileError::LeaseEnded))
    ));
    assert_eq!(linked(&fixture).await[0].artifact.newest.number, 3);
    let _ = release.send(());
}

#[cfg(unix)]
#[tokio::test]
async fn an_edit_that_grows_a_document_past_its_limit_is_refused() {
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    let mut body = b"One.\n".to_vec();
    body.resize(8 * 1024 * 1024 - 2, b'x');
    fs::write(fixture.folder.path().join("big.md"), &body).unwrap();
    let first = tools.call("publish_file", json!({"path": "big.md"})).await;
    let id = structured(&first)["artifactId"]
        .as_str()
        .unwrap()
        .to_owned();

    let grown = tools
        .call(
            "edit_artifact",
            json!({"artifactId": id, "edits": [{"old": "One.", "new": "One, and more."}]}),
        )
        .await;
    assert_eq!(refused(&grown), "too_large");
    let fits = tools
        .call(
            "edit_artifact",
            json!({"artifactId": id, "edits": [{"old": "One.", "new": "Two."}]}),
        )
        .await;
    assert_eq!(structured(&fits)["version"], 2);
    let _ = release.send(());
}

#[cfg(unix)]
#[tokio::test]
async fn a_revise_answers_its_retry_once_and_every_answer_lets_its_upload_go() {
    use nessa_conversation::application::{ArtifactRevise, ConversationError};
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    fs::write(fixture.folder.path().join("plan.md"), b"# Plan\n").unwrap();
    let first = tools.call("publish_file", json!({"path": "plan.md"})).await;
    let id = ArtifactId::parse(structured(&first)["artifactId"].as_str().unwrap()).unwrap();
    let conversation = fixture.source.to_string();
    let upload = |bytes: &'static [u8]| {
        let attachments = &fixture.attachments;
        let conversation = conversation.clone();
        async move {
            attachments.ownership.give(&conversation, "org", "owner");
            let stored = attachments
                .upload(&conversation, bytes, "text/markdown")
                .await;
            attachments.ownership.give(&conversation, "org", "person");
            attachments
                .held
                .hold("org", &conversation, bytes, "text/markdown");
            stored
        }
    };
    let ask = |stored: &nessa_attachments::domain::Attachment, base_version| ArtifactRevise {
        artifact: id,
        base_version,
        digest: stored.digest().to_string(),
        size: stored.size(),
        replace: false,
    };
    let held = |stored: &nessa_attachments::domain::Attachment| {
        fixture
            .attachments
            .store
            .held()
            .into_iter()
            .any(|hold| hold.stored().digest() == stored.digest())
    };

    let longest = "r".repeat(nessa_artifacts::application::WriteRequest::MAX_ID_BYTES);
    let mine = upload(b"# Plan\n\nmine\n").await;
    let written = fixture
        .service
        .revise(fixture.source.clone(), caller(&longest), ask(&mine, 1))
        .await
        .unwrap();
    assert_eq!((written.id, written.version), (id, 2));
    assert_eq!(written.change, 2);
    let mine = upload(b"# Plan\n\nmine\n").await;
    let again = fixture
        .service
        .revise(fixture.source.clone(), caller(&longest), ask(&mine, 1))
        .await
        .unwrap();
    let answered = nessa_artifacts::application::Written {
        added: false,
        ..written.clone()
    };
    assert_eq!(again, answered);
    assert!(
        !held(&mine),
        "the store keeps the bytes, the chat's upload goes"
    );
    assert_eq!(
        fixture.store.read(id, 2, 0, 1024).await.unwrap().1,
        b"# Plan\n\nmine\n"
    );

    let late = upload(b"# Plan\n\nlate\n").await;
    assert!(held(&late));
    let stale = fixture
        .service
        .revise(fixture.source.clone(), caller("revise-2"), ask(&late, 1))
        .await;
    assert!(
        matches!(stale, Err(ConversationError::StaleVersion)),
        "{stale:?}"
    );
    assert!(!held(&late));

    let listing = fixture
        .artifacts
        .artifact_versions(
            &nessa_chat_artifacts::ArtifactReach::Chat(
                fixture.source.clone(),
                nessa_chat_artifacts::CommentReader::Checked,
            ),
            &chat_caller("read"),
            &id,
        )
        .await
        .unwrap();
    assert_eq!(listing.versions.len(), 2);
    let stranger = nessa_conversation::application::ConversationCaller {
        principal_id: PrincipalId::new("stranger").unwrap(),
        ..caller("read")
    };
    assert!(matches!(
        fixture
            .artifacts
            .artifact_versions(
                &nessa_chat_artifacts::ArtifactReach::Chat(
                    fixture.source.clone(),
                    nessa_chat_artifacts::CommentReader::Checked
                ),
                &ChatCaller::from(&stranger),
                &id
            )
            .await,
        Err(nessa_chat_ports::ChatPortError::NotFound)
    ));

    fixture
        .artifacts
        .delete_artifact(chat_caller("write"), id)
        .await
        .unwrap();
    let after = fixture
        .service
        .revise(fixture.source.clone(), caller(&longest), ask(&mine, 1))
        .await;
    assert!(
        matches!(after, Err(ConversationError::ArtifactNotFound)),
        "a deleted document's answers go with it: {after:?}"
    );
    let _ = release.send(());
}

#[cfg(unix)]
#[tokio::test]
async fn an_agent_reads_one_version_of_a_document_in_pages() {
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    let mut body = b"# Plan\n\n".to_vec();
    body.resize(40 * 1024, b'a');
    body.extend_from_slice("é tail\n".as_bytes());
    fs::write(fixture.folder.path().join("plan.md"), &body).unwrap();
    let first = tools.call("publish_file", json!({"path": "plan.md"})).await;
    let id = structured(&first)["artifactId"]
        .as_str()
        .unwrap()
        .to_owned();

    let page = tools.call("read_artifact", json!({"artifactId": id})).await;
    let page = structured(&page);
    assert_eq!(page["version"], 1);
    assert_eq!(page["newestVersion"], 1);
    assert_eq!(page["name"], "plan.md");
    assert_eq!(page["mediaType"], "text/markdown");
    assert_eq!(page["bytes"], body.len());
    let next = page["next"].as_u64().unwrap();
    let mut read = page["content"].as_str().unwrap().to_owned();

    let patched = tools
        .call(
            "edit_artifact",
            json!({"artifactId": id, "edits": [{"old": "# Plan", "new": "# Plan, changed"}]}),
        )
        .await;
    assert_eq!(structured(&patched)["version"], 2);
    let rest = tools
        .call(
            "read_artifact",
            json!({"artifactId": id, "version": 1, "offset": next}),
        )
        .await;
    let rest = structured(&rest);
    assert_eq!(rest["version"], 1);
    assert_eq!(rest["newestVersion"], 2);
    assert!(rest["next"].is_null());
    read.push_str(rest["content"].as_str().unwrap());
    assert_eq!(read.as_bytes(), body.as_slice());

    let inside = body.len() - "é tail\n".len() + 1;
    let split = tools
        .call(
            "read_artifact",
            json!({"artifactId": id, "version": 1, "offset": inside}),
        )
        .await;
    assert_eq!(refused(&split), "bad_offset");
    let missing = tools
        .call("read_artifact", json!({"artifactId": id, "version": 3}))
        .await;
    assert_eq!(refused(&missing), "artifact_not_found");
    fs::write(fixture.folder.path().join("shot.png"), b"png").unwrap();
    let image = tools
        .call("publish_file", json!({"path": "shot.png"}))
        .await;
    let image = structured(&image)["artifactId"]
        .as_str()
        .unwrap()
        .to_owned();
    let plain = tools
        .call("read_artifact", json!({"artifactId": image}))
        .await;
    assert_eq!(refused(&plain), "not_a_document");
    let _ = release.send(());
}

#[cfg(unix)]
#[tokio::test]
async fn an_agent_lists_comments_and_replies_as_the_agent_for_the_person() {
    use nessa_artifacts::domain::{CommentAuthorKind, CommentText};
    use nessa_chat_artifacts::{ArtifactReach, CommentAsk, CommentReader};
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    fs::write(fixture.folder.path().join("plan.md"), b"# Plan\n\nOne.\n").unwrap();
    let first = tools.call("publish_file", json!({"path": "plan.md"})).await;
    let id = structured(&first)["artifactId"]
        .as_str()
        .unwrap()
        .to_owned();
    let artifact = ArtifactId::parse(&id).unwrap();
    let asked = fixture
        .artifacts
        .write_artifact_comment(
            ArtifactReach::Chat(fixture.source.clone(), CommentReader::Checked),
            chat_caller("comment"),
            chat_caller("comment"),
            artifact,
            CommentAsk::Thread {
                version: 1,
                anchor: None,
                text: CommentText::new("Say more about One.").unwrap(),
            },
        )
        .await
        .unwrap();
    let thread = asked.thread.thread.id.to_string();

    let listed = tools
        .call("list_artifact_comments", json!({"artifactId": id}))
        .await;
    let listed = structured(&listed);
    assert_eq!(listed["threads"][0]["commentId"], thread.as_str());
    assert_eq!(listed["threads"][0]["by"], "person");
    assert_eq!(listed["threads"][0]["text"], "Say more about One.");
    assert!(listed.get("next").is_none());

    let reply = json!({"artifactId": id, "commentId": thread, "text": "Added two lines."});
    let replied = tools.call("reply_to_artifact_comment", reply.clone()).await;
    assert_eq!(structured(&replied)["replyCount"], 1);
    let again = fixture
        .artifacts
        .artifact_comments(
            ArtifactReach::Chat(fixture.source.clone(), CommentReader::Checked),
            chat_caller("read"),
            artifact,
            None,
        )
        .await
        .unwrap();
    let written = &again.threads[0].thread.replies[0];
    assert_eq!(written.author.kind, CommentAuthorKind::Agent);
    assert_eq!(written.author.person, "person");
    assert_eq!(written.author.execution.as_deref(), Some("turn"));
    assert_eq!(written.text.as_str(), "Added two lines.");

    let replies = tools
        .call(
            "list_artifact_comments",
            json!({"artifactId": id, "threadId": thread}),
        )
        .await;
    assert_eq!(structured(&replies)["replies"][0]["by"], "agent");
    let gone = tools
        .call(
            "reply_to_artifact_comment",
            json!({"artifactId": id, "commentId": "0".repeat(32), "text": "?"}),
        )
        .await;
    assert_eq!(refused(&gone), "comment_target_gone");

    assert_eq!(
        refused(
            &tools
                .call(
                    "list_artifact_comments",
                    json!({"artifactId": id, "threadId": thread, "cursor": 0}),
                )
                .await
        ),
        "invalid_request"
    );

    let reply_count = || async {
        fixture
            .artifacts
            .artifact_comments(
                ArtifactReach::Chat(fixture.source.clone(), CommentReader::Checked),
                chat_caller("read"),
                artifact,
                None,
            )
            .await
            .unwrap()
            .threads[0]
            .thread
            .reply_count
    };
    fs::write(fixture.folder.path().join("gone.md"), b"# Gone\n").unwrap();
    let gone = tools.call("publish_file", json!({"path": "gone.md"})).await;
    let gone_id = structured(&gone)["artifactId"].as_str().unwrap().to_owned();
    let gone_artifact = ArtifactId::parse(&gone_id).unwrap();
    let gone_thread = fixture
        .artifacts
        .write_artifact_comment(
            ArtifactReach::Chat(fixture.source.clone(), CommentReader::Checked),
            chat_caller("gone-comment"),
            chat_caller("gone-comment"),
            gone_artifact,
            CommentAsk::Thread {
                version: 1,
                anchor: None,
                text: CommentText::new("Keep this?").unwrap(),
            },
        )
        .await
        .unwrap()
        .thread
        .thread
        .id
        .to_string();
    fixture
        .artifacts
        .delete_artifact(chat_caller("write"), gone_artifact)
        .await
        .unwrap();
    let removed = tools
        .call(
            "reply_to_artifact_comment",
            json!({"artifactId": gone_id, "commentId": gone_thread, "text": "late"}),
        )
        .await;
    assert_eq!(refused(&removed), "artifact_not_found");

    let _ = release.send(());
    let probe = json!({"artifactId": id, "commentId": "0".repeat(32), "text": "late"});
    let ended = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        loop {
            let code =
                refused(&tools.call("reply_to_artifact_comment", probe.clone()).await).to_owned();
            if code != "comment_target_gone" {
                return code;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the turn ends");
    assert_eq!(ended, "busy");
    let late = tools.call("reply_to_artifact_comment", reply.clone()).await;
    assert_eq!(refused(&late), ended);
    assert_eq!(
        reply_count().await,
        1,
        "a reply after its turn ended writes nothing"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn spec_workarea_025_a_saved_reply_that_cannot_be_read_back_may_have_happened() {
    use nessa_artifacts::application::ArtifactBytes;
    use nessa_artifacts::domain::{CommentAnchor, CommentText};
    use nessa_artifacts::infrastructure::{MemoryBytes, MemoryRecords};
    use nessa_chat_artifacts::{ArtifactReach, CommentAsk, CommentReader};
    let bytes = Arc::new(MemoryBytes::default());
    let held = bytes.clone();
    let fixture = published_over(move || {
        let store = ArtifactStore::new(Arc::new(MemoryRecords::default()), held);
        let (wiring, built) = artifact_store_wiring(store.clone());
        (store, wiring, built)
    })
    .await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    fs::write(fixture.folder.path().join("plan.md"), b"# Plan\n\nOne.\n").unwrap();
    let first = tools.call("publish_file", json!({"path": "plan.md"})).await;
    let id = structured(&first)["artifactId"]
        .as_str()
        .unwrap()
        .to_owned();
    let artifact = ArtifactId::parse(&id).unwrap();
    let reach = || ArtifactReach::Chat(fixture.source.clone(), CommentReader::Checked);
    let say = |action: &'static str, ask: CommentAsk| {
        let who = nessa_chat_ports::ChatCaller::from(&caller(action));
        fixture
            .artifacts
            .write_artifact_comment(reach(), who.clone(), who, artifact, ask)
    };
    let started = say(
        "start",
        CommentAsk::Thread {
            version: 1,
            anchor: Some(CommentAnchor::new("One.", "", "").unwrap()),
            text: CommentText::new("Say more.").unwrap(),
        },
    )
    .await
    .unwrap();
    let thread = started.thread.thread.id;
    let edited = tools
        .call(
            "edit_artifact",
            json!({"artifactId": id, "edits": [{"old": "One.", "new": "One, and more."}]}),
        )
        .await;
    assert_eq!(structured(&edited)["version"], 2);
    for entry in bytes.list().await.unwrap() {
        bytes.remove(entry.blob).await.unwrap();
    }
    let lost = say(
        "reply",
        CommentAsk::Reply {
            thread,
            text: CommentText::new("Kept.").unwrap(),
        },
    )
    .await;
    assert!(
        matches!(
            lost,
            Err(nessa_chat_ports::ChatPortError::OnceItHappened(_))
        ),
        "{lost:?}"
    );
    let kept = fixture
        .artifacts
        .artifact_replies(
            reach(),
            chat_caller("read"),
            artifact,
            thread,
            u64::MAX >> 1,
        )
        .await
        .unwrap();
    assert_eq!(kept.page.replies.len(), 1);
    let _ = release.send(());
}

#[cfg(unix)]
#[tokio::test]
async fn an_edit_for_a_comment_thread_records_the_thread_while_the_store_holds_it() {
    use nessa_artifacts::domain::CommentText;
    use nessa_chat_artifacts::{ArtifactReach, CommentAsk, CommentReader};
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    fs::write(fixture.folder.path().join("plan.md"), b"# Plan\n\nOne.\n").unwrap();
    let first = tools.call("publish_file", json!({"path": "plan.md"})).await;
    let id = structured(&first)["artifactId"]
        .as_str()
        .unwrap()
        .to_owned();
    let artifact = ArtifactId::parse(&id).unwrap();
    let thread = fixture
        .artifacts
        .write_artifact_comment(
            ArtifactReach::Chat(fixture.source.clone(), CommentReader::Checked),
            chat_caller("comment"),
            chat_caller("comment"),
            artifact,
            CommentAsk::Thread {
                version: 1,
                anchor: None,
                text: CommentText::new("Say more about One.").unwrap(),
            },
        )
        .await
        .unwrap()
        .thread
        .thread
        .id;

    let edited = tools
        .call(
            "edit_artifact",
            json!({"artifactId": id, "commentId": thread.to_string(), "edits": [{"old": "One.", "new": "One, and more."}]}),
        )
        .await;
    assert_eq!(structured(&edited)["version"], 2);
    let newest = || async { linked(&fixture).await.remove(0).artifact.newest };
    assert_eq!(newest().await.number, 2);
    assert_eq!(newest().await.comment, Some(thread.as_artifact_id()));

    let unknown = tools
        .call(
            "edit_artifact",
            json!({"artifactId": id, "commentId": "0".repeat(32), "edits": [{"old": "more", "new": "less"}]}),
        )
        .await;
    assert_eq!(refused(&unknown), "comment_target_gone");
    assert_eq!(newest().await.number, 2, "a refused edit records nothing");

    fixture
        .artifacts
        .write_artifact_comment(
            ArtifactReach::Chat(fixture.source.clone(), CommentReader::Checked),
            chat_caller("resolve"),
            chat_caller("resolve"),
            artifact,
            CommentAsk::Resolve {
                thread,
                resolved: true,
            },
        )
        .await
        .unwrap();
    let after_resolve = tools
        .call(
            "edit_artifact",
            json!({"artifactId": id, "commentId": thread.to_string(), "edits": [{"old": "more", "new": "most"}]}),
        )
        .await;
    assert_eq!(structured(&after_resolve)["version"], 3);
    let plain = tools
        .call(
            "edit_artifact",
            json!({"artifactId": id, "edits": [{"old": "most", "new": "all"}]}),
        )
        .await;
    assert_eq!(structured(&plain)["version"], 4);
    assert_eq!(
        newest().await.comment,
        None,
        "an edit naming no thread has no cause"
    );
    let _ = release.send(());
}

#[cfg(unix)]
#[tokio::test]
async fn an_agent_lists_the_chats_artifacts_newest_first_with_their_open_threads() {
    use nessa_artifacts::domain::CommentText;
    use nessa_chat_artifacts::{ArtifactReach, ArtifactsPage, CommentAsk, CommentReader};
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    let empty = tools.call("list_artifacts", json!({})).await;
    assert_eq!(structured(&empty)["artifacts"], json!([]));
    fs::write(fixture.folder.path().join("plan.md"), b"# Plan\n").unwrap();
    let plan = tools.call("publish_file", json!({"path": "plan.md"})).await;
    let plan = structured(&plan)["artifactId"].as_str().unwrap().to_owned();
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    fs::write(fixture.folder.path().join("notes.md"), b"# Notes\n").unwrap();
    let notes = tools
        .call("publish_file", json!({"path": "notes.md"}))
        .await;
    let notes = structured(&notes)["artifactId"]
        .as_str()
        .unwrap()
        .to_owned();
    for text in ["First?", "Second?"] {
        fixture
            .artifacts
            .write_artifact_comment(
                ArtifactReach::Chat(fixture.source.clone(), CommentReader::Checked),
                chat_caller(text),
                chat_caller(text),
                ArtifactId::parse(&plan).unwrap(),
                CommentAsk::Thread {
                    version: 1,
                    anchor: None,
                    text: CommentText::new(text).unwrap(),
                },
            )
            .await
            .unwrap();
    }

    let listed = tools.call("list_artifacts", json!({})).await;
    let listed = structured(&listed);
    let rows = listed["artifacts"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["artifactId"], notes.as_str());
    assert_eq!(rows[0]["name"], "notes.md");
    assert_eq!(rows[0]["mediaType"], "text/markdown");
    assert_eq!(rows[0]["newestVersion"], 1);
    assert_eq!(rows[0]["openThreads"], 0);
    assert_eq!(rows[1]["artifactId"], plan.as_str());
    assert_eq!(rows[1]["openThreads"], 2);
    assert!(listed.get("next").is_none());

    let cursor = format!("{}.{}", rows[0]["recordedAt"], notes);
    let rest = tools
        .call("list_artifacts", json!({"cursor": cursor}))
        .await;
    let rest = structured(&rest)["artifacts"].as_array().unwrap().clone();
    assert_eq!(rest.len(), 1);
    assert_eq!(rest[0]["artifactId"], plan.as_str());
    assert_eq!(
        refused(
            &tools
                .call("list_artifacts", json!({"cursor": "later"}))
                .await
        ),
        "invalid_request"
    );
    assert_eq!(ArtifactsPage::read_cursor("12.x"), None);
    assert_eq!(
        ArtifactsPage::read_cursor(&format!("12.{plan}")),
        Some((12, ArtifactId::parse(&plan).unwrap()))
    );
    let _ = release.send(());
}

#[cfg(unix)]
#[tokio::test]
async fn an_asked_artifact_is_given_as_the_chat_lists_it_when_each_turn_starts() {
    use nessa_agent_domain::agent_execution::prompts::ArtifactShown;
    use nessa_conversation::application::SubmittedArtifact;
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    fs::write(fixture.folder.path().join("plan.md"), b"# Plan\n\nOne.\n").unwrap();
    let first = tools.call("publish_file", json!({"path": "plan.md"})).await;
    let id = structured(&first)["artifactId"]
        .as_str()
        .unwrap()
        .to_owned();
    let patched = tools
        .call(
            "edit_artifact",
            json!({"artifactId": id, "edits": [{"old": "One.", "new": "Two."}]}),
        )
        .await;
    assert_eq!(structured(&patched)["version"], 2);
    let _ = release.send(());
    let ask = || SubmittedMessage {
        text: "make it clearer".into(),
        artifact: Some(SubmittedArtifact {
            artifact: id.clone(),
            version: 1,
            quote: Some("One.".into()),
            comment: None,
        }),
        ..SubmittedMessage::default()
    };
    let given = |execution: &'static str| {
        let provider = fixture.provider.clone();
        async move {
            nessa_timer::clock::timeout(std::time::Duration::from_secs(10), async {
                loop {
                    let found = {
                        let executions = provider.executions.lock().unwrap().clone();
                        executions
                            .iter()
                            .position(|id| id == execution)
                            .map(|at| provider.messages.lock().unwrap()[at].clone())
                    };
                    if let Some(message) = found {
                        break message;
                    }
                    tokio::task::yield_now().await;
                }
            })
            .await
            .unwrap()
        }
    };
    fixture
        .service
        .submit(
            fixture.source.clone(),
            caller("asked"),
            "asked".into(),
            ask(),
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    let asked = given("asked").await;
    assert_eq!(asked.text_str(), "make it clearer");
    assert_eq!(asked.artifact().unwrap().artifact().to_string(), id);
    assert_eq!(asked.artifact().unwrap().version(), 1);
    assert_eq!(asked.artifact().unwrap().quote(), Some("One."));
    assert_eq!(
        asked.artifact_shown(),
        Some(&ArtifactShown::Listed {
            name: "plan.md".into(),
            media_type: "text/markdown".into(),
            newest: 2,
        })
    );

    fixture
        .artifacts
        .delete_artifact(chat_caller("delete"), ArtifactId::parse(&id).unwrap())
        .await
        .unwrap();
    fixture
        .service
        .submit(
            fixture.source.clone(),
            caller("again"),
            "again".into(),
            ask(),
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    let again = given("again").await;
    assert_eq!(again.artifact_shown(), Some(&ArtifactShown::Removed));

    let live = fixture
        .service
        .test_resolve_agent(&fixture.source, &caller("read"))
        .await
        .unwrap();
    let snapshot = live.session().snapshot().await.unwrap();
    let saved = snapshot
        .invocations
        .iter()
        .find(|record| record.request.execution_id.as_str() == "asked")
        .unwrap();
    assert_eq!(saved.request.user_message.artifact(), asked.artifact());
    assert_eq!(saved.request.user_message.artifact_shown(), None);
    assert_eq!(saved.request.user_message.text_str(), "make it clearer");
}

#[cfg(unix)]
#[tokio::test]
async fn a_send_from_a_comment_thread_is_refused_unless_the_store_holds_it() {
    use nessa_artifacts::domain::CommentText;
    use nessa_chat_artifacts::{ArtifactReach, CommentAsk, CommentReader};
    use nessa_conversation::application::{ConversationError, SubmittedArtifact};
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    fs::write(fixture.folder.path().join("plan.md"), b"# Plan\n").unwrap();
    let first = tools.call("publish_file", json!({"path": "plan.md"})).await;
    let id = structured(&first)["artifactId"]
        .as_str()
        .unwrap()
        .to_owned();
    fs::write(fixture.folder.path().join("other.md"), b"# Other\n").unwrap();
    let other = tools
        .call("publish_file", json!({"path": "other.md"}))
        .await;
    let other = structured(&other)["artifactId"]
        .as_str()
        .unwrap()
        .to_owned();
    let _ = release.send(());
    let thread = fixture
        .artifacts
        .write_artifact_comment(
            ArtifactReach::Chat(fixture.source.clone(), CommentReader::Checked),
            chat_caller("comment"),
            chat_caller("comment"),
            ArtifactId::parse(&id).unwrap(),
            CommentAsk::Thread {
                version: 1,
                anchor: None,
                text: CommentText::new("Shorter?").unwrap(),
            },
        )
        .await
        .unwrap()
        .thread
        .thread
        .id
        .to_string();
    let ask = |artifact: &str, comment: &str| SubmittedMessage {
        text: "Shorter?".into(),
        artifact: Some(SubmittedArtifact {
            artifact: artifact.to_owned(),
            version: 1,
            quote: None,
            comment: Some(comment.to_owned()),
        }),
        ..SubmittedMessage::default()
    };
    let send = |execution: &'static str, message: SubmittedMessage| {
        fixture.service.submit(
            fixture.source.clone(),
            caller(execution),
            execution.into(),
            message,
            SubmissionMode::Queue,
        )
    };
    assert!(matches!(
        send("unknown", ask(&id, &"0".repeat(32))).await,
        Err(ConversationError::CommentTargetGone)
    ));
    assert!(
        matches!(
            send("elsewhere", ask(&other, &thread)).await,
            Err(ConversationError::CommentTargetGone)
        ),
        "a thread of another artifact is not this one's"
    );
    let admitted = send("asked", ask(&id, &thread)).await.unwrap();
    fixture
        .artifacts
        .delete_artifact(chat_caller("delete"), ArtifactId::parse(&id).unwrap())
        .await
        .unwrap();
    let retried = send("asked", ask(&id, &thread)).await.unwrap();
    assert_eq!(
        retried.execution_id, admitted.execution_id,
        "a retry is answered as it was"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn transcript_tools_are_bound_to_the_calling_chat() {
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    let identity = tools.call("whoami", json!({})).await;
    assert_eq!(
        identity["structuredContent"]["sessionId"],
        fixture.source.to_string(),
        "{identity}"
    );
    assert_eq!(identity["structuredContent"]["activeTurnId"], "turn");
    let invalid = tools
        .call("whoami", json!({"conversationId":id().to_string()}))
        .await;
    assert_eq!(invalid["isError"], true);
    let page = tools
        .call("read_transcript", json!({"includeTools":true}))
        .await;
    assert_eq!(page["isError"], false, "{page}");
    assert_eq!(
        page["structuredContent"]["rootSessionId"],
        fixture.source.to_string()
    );
    let found = tools
        .call("search_transcript", json!({"query":"ACTIVE"}))
        .await;
    assert_eq!(
        found["structuredContent"]["items"][0]["said"], "active",
        "{found}"
    );
    let refused = tools
        .call(
            "read_transcript",
            json!({"conversationId":id().to_string()}),
        )
        .await;
    assert_eq!(refused["isError"], true);
    let missing = tools
        .call(
            "read_attachment",
            json!({"attachmentId":format!("sha256:{}","a".repeat(64))}),
        )
        .await;
    assert_eq!(
        missing["structuredContent"]["error"], "attachment_not_found",
        "{missing}"
    );
    let _ = release.send(());
}

#[cfg(unix)]
#[path = "publish_page.rs"]
mod publish_page_tests;

#[cfg(unix)]
#[path = "show_page.rs"]
mod show_page_tests;

#[tokio::test]
async fn spec_dhlp_001_the_helper_reads_the_start_of_an_artifact_and_says_when_it_is_cut() {
    use nessa_auth_ports::domain::{Owner, PrincipalId};
    use nessa_conversation::application::ConversationSummaries;
    use nessa_conversation::domain::{Conversation, ConversationRole, Creation};
    use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
    use nessa_types::agents::AgentId;
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    let long = format!("{}é tail", "x".repeat(16 * 1024 - 1));
    let plain = "y".repeat(16 * 1024 + 1);
    for (name, text) in [
        ("short.txt", "  kept whole\n"),
        ("long.txt", long.as_str()),
        ("plain.txt", plain.as_str()),
    ] {
        fs::write(fixture.folder.path().join(name), text).unwrap();
        let sent = tools.call("publish_file", json!({"path": name})).await;
        assert_eq!(sent["isError"], false, "{sent}");
    }
    let _ = release.send(());

    let (org, person) = (
        OrganizationId::new("org").unwrap(),
        PrincipalId::new("person").unwrap(),
    );
    let helper = ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap();
    let made = Conversation::new(
        helper.clone(),
        Creation::new(
            Owner::person(org.clone(), person.clone()),
            person.clone(),
            "decision-helper".into(),
            "make-helper".into(),
            1_000,
        )
        .unwrap(),
        AgentId::CLAUDE,
        ConversationModelId::new("test").unwrap(),
        ConversationApprovalMode::Ask,
    )
    .with_role(ConversationRole::DecisionHelper);
    ConversationRepository::create(fixture.metadata.as_ref(), made)
        .await
        .unwrap();
    ConversationSummaries::register_channel_helper(
        fixture.metadata.as_ref(),
        &org,
        "default",
        &person,
        &helper,
        1_000,
    )
    .await
    .unwrap();

    let listed = fixture
        .service
        .helper_list_project_artifacts(&helper, &caller("list"), Some(fixture.source.clone()))
        .await
        .unwrap();
    let artifacts = listed["artifacts"].as_array().unwrap();
    assert_eq!(artifacts.len(), 3);
    for artifact in artifacts {
        let read = fixture
            .service
            .helper_read_project_artifact(
                &helper,
                &caller("read"),
                fixture.source.clone(),
                artifact["artifactId"].as_str().unwrap().to_owned(),
                None,
            )
            .await
            .unwrap();
        let (content, cut) = match artifact["name"].as_str().unwrap() {
            "short.txt" => ("  kept whole\n".to_owned(), false),
            "plain.txt" => ("y".repeat(16 * 1024), true),
            _ => ("x".repeat(16 * 1024 - 1), true),
        };
        assert_eq!(read["content"], content);
        assert_eq!(read["truncated"], cut);
    }
}

fn with_bytes_faults(
    faults: nessa_artifacts::infrastructure::Faults<nessa_artifacts::infrastructure::BytesFault>,
) -> impl FnOnce() -> (
    ArtifactStore,
    nessa_conversation::application::ChatPartsWiring,
    BuiltArtifacts,
) {
    use nessa_artifacts::infrastructure::{FaultyBytes, MemoryBytes, MemoryRecords};
    move || {
        let store = ArtifactStore::new(
            Arc::new(MemoryRecords::default()),
            Arc::new(FaultyBytes::new(Arc::new(MemoryBytes::default()), faults)),
        );
        let (wiring, built) = artifact_store_wiring(store.clone());
        (store, wiring, built)
    }
}

#[cfg(unix)]
#[tokio::test]
async fn spec_artstore_012_a_publish_during_a_transfer_stays_one_document() {
    use nessa_artifacts::infrastructure::{BytesFault, Faults, Gate};
    use nessa_auth_ports::domain::{GroupId, Owner, OwnerRef};
    use nessa_conversation::application::OwnerTransfer;
    let faults = Faults::default();
    let fixture = published_over(with_bytes_faults(faults.clone())).await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    let page = fixture.folder.path().join("page.txt");
    fs::write(&page, b"<p>one</p>").unwrap();
    let first = tools
        .call("publish_file", json!({"path": "page.txt"}))
        .await;
    let id = ArtifactId::parse(structured(&first)["artifactId"].as_str().unwrap()).unwrap();

    fs::write(&page, b"<p>two</p>").unwrap();
    let gate = Gate::default();
    faults.next(BytesFault::Slow(gate.clone()));
    let arguments = json!({"path": "page.txt"});
    let mut publish = Box::pin(tools.call("publish_file", arguments));
    tokio::select! {
        early = &mut publish => panic!("the bytes are held: {early}"),
        () = gate.reached() => {}
    }
    let moving = fixture.service.test_owner_moves_moving().await;
    gate.open();
    let waits = tokio::time::timeout(std::time::Duration::from_millis(100), &mut publish).await;
    assert!(waits.is_err(), "a publish waits for a transfer: {waits:?}");
    let organization = OrganizationId::new("org").unwrap();
    let team = Owner::new(
        organization.clone(),
        OwnerRef::Group(GroupId::new("team").unwrap()),
    );
    let moved = fixture
        .metadata
        .transfer(
            &fixture.source,
            &OwnerTransfer {
                from: Owner::person(organization, PrincipalId::new("person").unwrap()),
                to: team.clone(),
                initiator: PrincipalId::new("person").unwrap(),
                surface: "panel".into(),
                action: "transfer".into(),
                at_ms: 1,
            },
            &moving,
        )
        .await
        .unwrap();
    assert!(moved);
    drop(moving);
    let second = publish.await;
    assert_eq!(structured(&second)["version"], 2);
    assert_eq!(structured(&second)["artifactId"], id.to_string());
    let artifacts = linked(&fixture).await;
    assert_eq!(artifacts.len(), 1);
    assert_eq!(artifacts[0].artifact.owner.owner, team);
    let _ = release.send(());
}

#[cfg(unix)]
#[tokio::test]
async fn spec_artstore_012_a_write_whose_caller_went_away_is_waited_for() {
    use nessa_artifacts::infrastructure::{
        BytesFault, Faults, FaultyBytes, FaultyRecords, Gate, MemoryBytes, MemoryRecords,
        RecordsFault,
    };
    let (records, bytes) = (Faults::default(), Faults::default());
    let store = ArtifactStore::new(
        Arc::new(FaultyRecords::new(
            Arc::new(MemoryRecords::default()),
            records.clone(),
        )),
        Arc::new(FaultyBytes::new(
            Arc::new(MemoryBytes::default()),
            bytes.clone(),
        )),
    );
    let fixture = published_over(move || {
        let built = BuiltArtifacts::default();
        let sink = built.clone();
        let store_for_wiring = store.clone();
        let wiring = nessa_conversation::application::ChatPartsWiring::new(move |facts| {
            let artifacts = Arc::new(ChatArtifacts::new(facts));
            artifacts.bind_artifacts(store_for_wiring, [0xaa; 16]);
            sink.set(artifacts.clone());
            artifacts
        });
        (store, wiring, built)
    })
    .await;
    let service = &fixture.service;
    let artifacts = &fixture.artifacts;
    let release = hold_turn(service, &fixture.provider, &fixture.source, "turn").await;
    fs::write(fixture.folder.path().join("page.txt"), b"<p>one</p>").unwrap();
    let source = admitted_publish(service, &fixture.source, "publish").await;
    let lease = ConversationService::test_lease_write(&source).unwrap();
    let live = service.test_live_agent(&fixture.source).await.unwrap();
    let manager = live.session();
    let moments = std::time::Duration::from_millis(100);

    let (placing, writing) = (Gate::default(), Gate::default());
    bytes.next(BytesFault::Slow(placing.clone()));
    let mut publish = Box::pin(artifacts.publish_file(chat_source(source), "page.txt", None, None));
    tokio::select! {
        early = &mut publish => panic!("the bytes are held: {early:?}"),
        () = placing.reached() => {}
    }
    records.next(RecordsFault::Slow(writing.clone()));
    placing.open();
    tokio::select! {
        early = &mut publish => panic!("the record is held: {early:?}"),
        () = writing.reached() => {}
    }
    drop(publish);
    let moving = service.test_owner_moves_moving();
    assert!(tokio::time::timeout(moments, moving).await.is_err());
    let ending = manager.while_lease_writes(&lease, async {});
    assert!(tokio::time::timeout(moments, ending).await.is_err());
    writing.open();
    drop(service.test_owner_moves_moving().await);
    manager.while_lease_writes(&lease, async {}).await.unwrap();
    let kept = linked(&fixture).await;
    assert_eq!(kept.len(), 1);

    let removing = Gate::default();
    records.next(RecordsFault::Slow(removing.clone()));
    let mut deleting = Box::pin(artifacts.delete_artifact(
        nessa_chat_ports::ChatCaller::from(&caller("delete")),
        kept[0].artifact.id,
    ));
    tokio::select! {
        early = &mut deleting => panic!("the record is held: {early:?}"),
        () = removing.reached() => {}
    }
    drop(deleting);
    let moving = service.test_owner_moves_moving();
    assert!(tokio::time::timeout(moments, moving).await.is_err());
    removing.open();
    drop(service.test_owner_moves_moving().await);
    assert!(linked(&fixture).await.is_empty());
    let _ = release.send(());
}

#[cfg(unix)]
async fn admitted_publish(
    service: &ConversationService,
    source: &ConversationId,
    action: &str,
) -> nessa_conversation::application::AgentToolSource {
    let (_stop, stopped) = tokio::sync::watch::channel(false);
    let request = AgentToolRequest {
        logical: action.to_owned(),
        command: action.to_owned(),
    };
    let call = uuid::Uuid::new_v4().to_string();
    service
        .admit_agent_tool(
            source.clone(),
            call,
            "publish_file".into(),
            None,
            request,
            stopped,
        )
        .await
        .unwrap()
}

#[cfg(unix)]
#[tokio::test]
async fn spec_artstore_003_a_publish_asked_again_answers_the_first_even_when_the_file_changed() {
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let page = fixture.folder.path().join("page.txt");
    fs::write(&page, b"<p>one</p>").unwrap();
    let source = fixture.source.clone();
    let publish = |action: &str| {
        let live = fixture.service.clone();
        let artifacts = fixture.artifacts.clone();
        let source = source.clone();
        let action = action.to_owned();
        async move {
            let (_stop, stopped) = tokio::sync::watch::channel(false);
            let source = live
                .admit_agent_tool(
                    source,
                    uuid::Uuid::new_v4().to_string(),
                    "publish_file".into(),
                    None,
                    AgentToolRequest {
                        logical: action.clone(),
                        command: action,
                    },
                    stopped,
                )
                .await
                .unwrap();
            artifacts
                .publish_file(chat_source(source), "page.txt", None, None)
                .await
        }
    };
    use nessa_chat_artifacts::PublishedFileAnswer;
    let first = publish("publish-1").await.unwrap();
    fs::write(&page, b"<p>two</p>").unwrap();
    let again = PublishedFileAnswer {
        written: nessa_artifacts::application::Written {
            added: false,
            ..first.written.clone()
        },
        ..first
    };
    assert_eq!(publish("publish-1").await.unwrap(), again);
    fs::remove_file(&page).unwrap();
    assert_eq!(publish("publish-1").await.unwrap(), again);
    assert_eq!(linked(&fixture).await[0].artifact.newest.number, 1);
    fs::write(&page, b"<p>two</p>").unwrap();
    assert_eq!(publish("publish-2").await.unwrap().written.version, 2);
    let _ = release.send(());
}

#[cfg(unix)]
#[tokio::test]
async fn spec_artstore_024_a_delete_asked_again_is_answered_as_the_first() {
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    fs::write(fixture.folder.path().join("page.html"), b"<p>one</p>").unwrap();
    let first = tools
        .call("publish_file", json!({"path": "page.html"}))
        .await;
    let id = ArtifactId::parse(structured(&first)["artifactId"].as_str().unwrap()).unwrap();
    for _ in 0..2 {
        fixture
            .artifacts
            .delete_artifact(nessa_chat_ports::ChatCaller::from(&caller("write")), id)
            .await
            .unwrap();
    }
    assert!(matches!(
        fixture
            .artifacts
            .delete_artifact(nessa_chat_ports::ChatCaller::from(&caller("another")), id)
            .await,
        Err(nessa_chat_ports::ChatPortError::ArtifactNotFound)
    ));
    let _ = release.send(());
}

#[cfg(unix)]
#[tokio::test]
async fn spec_artstore_012_half_finished_chat_deletion_recovers_via_finish_deletions() {
    use nessa_artifacts::application::ChatArtifacts as DeleteMode;
    use nessa_artifacts::infrastructure::{
        Faults, FaultyRecords, MemoryBytes, MemoryRecords, RecordsFault,
    };
    use nessa_conversation::application::ConversationError;
    let faults = Faults::default();
    let faults_for_store = faults.clone();
    let fixture = published_over(move || {
        let store = ArtifactStore::new(
            Arc::new(FaultyRecords::new(
                Arc::new(MemoryRecords::default()),
                faults_for_store,
            )),
            Arc::new(MemoryBytes::default()),
        );
        let (wiring, built) = artifact_store_wiring(store.clone());
        (store, wiring, built)
    })
    .await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    fs::write(fixture.folder.path().join("page.html"), b"<p>one</p>").unwrap();
    let first = tools
        .call("publish_file", json!({"path": "page.html"}))
        .await;
    let id = ArtifactId::parse(structured(&first)["artifactId"].as_str().unwrap()).unwrap();
    let _ = release.send(());

    faults.next(RecordsFault::Offline);
    let incomplete = fixture
        .service
        .delete_with(
            fixture.source.clone(),
            caller("delete-chat"),
            DeleteMode::Delete,
        )
        .await;
    assert!(
        matches!(
            &incomplete,
            Err(ConversationError::DeletionIncomplete(failures))
                if failures.artifacts.is_some()
        ),
        "expected DeletionIncomplete with artifacts failure, got: {incomplete:?}"
    );
    assert!(
        fixture.store.artifact(id).await.unwrap().is_some(),
        "artifact must remain until chat_deleted completes"
    );

    let finished = fixture.service.finish_deletions().await.unwrap();
    assert!(finished.unfinished.is_empty(), "{:?}", finished.unfinished);
    assert_eq!(finished.unreadable, 0);
    assert!(
        fixture.store.artifact(id).await.unwrap().is_none(),
        "finish_deletions must remove the artifact idempotently"
    );
    assert!(linked(&fixture).await.is_empty());
}

#[cfg(unix)]
#[path = "show_view.rs"]
mod show_view_tests;

#[cfg(unix)]
#[path = "show_timer.rs"]
mod show_timer_tests;

#[cfg(unix)]
#[path = "investigation.rs"]
mod investigation_tests;
