use super::*;
use crate::attachments::ConversationHolds;
use crate::infrastructure::LocalFolderFiles;
use nessa_attachments::application::AttachmentLimits;
use nessa_attachments::test_support::Fixture as Attachments;
use nessa_sdk::application::agent_execution::sessions::published_files;
use sha2::{Digest, Sha256};
use std::fs;

struct Published {
    service: ConversationService,
    provider: Arc<ProviderFactory>,
    attachments: Attachments,
    audit: Arc<Audit>,
    folder: tempfile::TempDir,
    source: ConversationId,
    _data: tempfile::TempDir,
}

async fn published() -> Published {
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
            .with_access_policy(crate::conversation_test_support::access_policy()),
    );
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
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
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(RuntimeMessageCommitClock::new()),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        Some(folder.path().to_string_lossy().into_owned()),
    )
    .unwrap();
    service.bind_folder_files(Arc::new(LocalFolderFiles));
    let audit = Arc::new(Audit::default());
    service.bind_agent_tool_audit(audit.clone());
    let source = id();
    attachments
        .ownership
        .give(&source.to_string(), "org", "person");
    opened(&service, &provider, &source).await;
    Published {
        service,
        provider,
        attachments,
        audit,
        folder,
        source,
        _data: data,
    }
}

struct Tools {
    client: McpClient,
    _grants: ConversationGrants,
    _grant: nessa_sdk::infrastructure::acp::sessions::StandInGrant,
}

impl Tools {
    async fn call(&mut self, tool: &str, arguments: Value) -> Value {
        self.client.call(tool, arguments).await
    }
}

async fn client(fixture: &Published) -> Tools {
    let tools = ConversationTools::new();
    tools.attach(fixture.service.clone());
    let servers = McpServers::new(Vec::new(), Arc::new(RuntimeClock::new())).unwrap();
    let grants = ConversationGrants::new(servers.clone(), Arc::new(OsTokens));
    let grant = grants.grant(&SessionId::new(fixture.source.to_string()).unwrap());
    let key = ConfigurationKey::new([9; 32]);
    let digest = built_in_digest(&key, tools.as_ref());
    let relay = Arc::new(Relay::new(servers, grants.clone(), key).with_built_in(tools));
    let (client, _serving) =
        McpClient::connect(relay, digest, grant.environment()[0].1.clone()).await;
    Tools {
        client,
        _grants: grants,
        _grant: grant,
    }
}

async fn outputs(fixture: &Published) -> Vec<(String, String)> {
    let live = fixture
        .service
        .resolve(&fixture.source, &caller("read"))
        .await
        .unwrap();
    let snapshot = live.agent.session_manager().snapshot().await.unwrap();
    published_files(&snapshot.artifacts)
        .into_iter()
        .map(|record| {
            (
                record.name.as_str().to_owned(),
                record.file.digest().to_string(),
            )
        })
        .collect()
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
    let plan = fixture.folder.path().join("out/plan.md");

    fs::write(&plan, b"# Plan v1\n").unwrap();
    let first = tools
        .call("publish_file", json!({"path": "out/plan.md"}))
        .await;
    assert_eq!(first["isError"], false, "{first}");
    assert_eq!(first["structuredContent"]["name"], "plan.md");
    assert_eq!(first["structuredContent"]["mediaType"], "text/markdown");
    assert_eq!(first["structuredContent"]["kept"], "held");
    assert_eq!(first["structuredContent"]["digest"], digest(b"# Plan v1\n"));
    assert_eq!(
        outputs(&fixture).await,
        [("plan.md".to_owned(), digest(b"# Plan v1\n"))]
    );
    {
        let records = fixture.audit.records.lock().unwrap();
        assert_eq!(records.last().unwrap().tool, "publish_file");
        assert!(records.last().unwrap().allowed);
        assert_eq!(records.last().unwrap().policies, ["owner.publish_file"]);
    }

    fs::write(&plan, b"# Plan v2\n").unwrap();
    let second = tools
        .call("publish_file", json!({"path": "out/plan.md"}))
        .await;
    assert_eq!(second["structuredContent"]["kept"], "held", "{second}");
    assert_eq!(
        outputs(&fixture).await,
        [("plan.md".to_owned(), digest(b"# Plan v2\n"))]
    );

    fs::write(&plan, b"# Plan v1\n").unwrap();
    let third = tools
        .call("publish_file", json!({"path": "out/plan.md"}))
        .await;
    assert_eq!(third["structuredContent"]["kept"], "alreadyHeld", "{third}");
    assert_eq!(
        outputs(&fixture).await,
        [("plan.md".to_owned(), digest(b"# Plan v1\n"))]
    );

    let renamed = tools
        .call(
            "publish_file",
            json!({"path": plan.to_str().unwrap(), "name": "Plan.md", "mediaType": "text/plain"}),
        )
        .await;
    assert_eq!(
        renamed["structuredContent"]["mediaType"], "text/plain",
        "{renamed}"
    );
    assert_eq!(
        outputs(&fixture).await,
        [
            ("plan.md".to_owned(), digest(b"# Plan v1\n")),
            ("Plan.md".to_owned(), digest(b"# Plan v1\n")),
        ]
    );
    let held: Vec<_> = fixture
        .attachments
        .store
        .held()
        .into_iter()
        .map(|hold| hold.stored().digest().to_string())
        .collect();
    assert!(held.contains(&digest(b"# Plan v1\n")));
    assert!(held.contains(&digest(b"# Plan v2\n")));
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
    assert!(fixture.attachments.store.held().is_empty());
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
    assert!(fixture.attachments.store.held().is_empty());
}

#[cfg(unix)]
#[tokio::test]
async fn a_deleted_output_lets_go_of_its_bytes_and_can_be_published_again() {
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    fs::write(fixture.folder.path().join("page.html"), b"<p>one</p>").unwrap();
    let first = tools
        .call("publish_file", json!({"path": "page.html"}))
        .await;
    assert_eq!(first["isError"], false, "{first}");
    let artifact = nessa_sdk::application::agent_execution::sessions::ArtifactId::parse(
        first["structuredContent"]["artifactId"].as_str().unwrap(),
    )
    .unwrap();
    let held = |fixture: &Published| {
        fixture
            .attachments
            .store
            .held()
            .into_iter()
            .any(|hold| hold.stored().digest().to_string() == digest(b"<p>one</p>"))
    };
    assert!(held(&fixture));

    fixture
        .service
        .unpublish(fixture.source.clone(), caller("write"), artifact)
        .await
        .unwrap();
    assert!(outputs(&fixture).await.is_empty());
    assert!(!held(&fixture));

    let again = tools
        .call("publish_file", json!({"path": "page.html"}))
        .await;
    assert_eq!(again["structuredContent"]["kept"], "held", "{again}");
    assert_ne!(
        again["structuredContent"]["artifactId"], first["structuredContent"]["artifactId"],
        "a deleted artifact's id is never reused"
    );
    assert_eq!(again["structuredContent"]["version"], 1);
    assert_eq!(
        outputs(&fixture).await,
        [("page.html".to_owned(), digest(b"<p>one</p>"))]
    );
    assert!(held(&fixture));
    fs::write(fixture.folder.path().join("page.html"), b"<p>two</p>").unwrap();
    let next = tools
        .call("publish_file", json!({"path": "page.html"}))
        .await;
    assert_eq!(
        next["structuredContent"]["artifactId"],
        again["structuredContent"]["artifactId"]
    );
    assert_eq!(next["structuredContent"]["version"], 2);
    assert!(matches!(
        fixture
            .service
            .unpublish(fixture.source.clone(), caller("write"), artifact)
            .await,
        Err(crate::application::ConversationError::ArtifactNotFound)
    ));
    let _ = release.send(());
}

#[test]
fn an_id_no_version_records_is_not_found_even_when_owed_releases_finished() {
    use crate::application::service::unpublish::removal_answer;
    use nessa_sdk::application::agent_execution::sessions::ArtifactRemoval;
    assert!(removal_answer(Ok(ArtifactRemoval::Removed)).is_ok());
    for outcome in [ArtifactRemoval::Released, ArtifactRemoval::NotFound] {
        assert!(matches!(
            removal_answer(Ok(outcome)),
            Err(crate::application::ConversationError::ArtifactNotFound)
        ));
    }
}
