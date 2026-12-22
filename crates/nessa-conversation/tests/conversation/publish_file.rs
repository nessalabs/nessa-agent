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
    metadata: Arc<LocalConversationStore>,
    _data: tempfile::TempDir,
}

async fn published() -> Published {
    published_with(None).await
}

async fn published_with(
    listing: Option<Arc<crate::application::ArtifactListingIndex>>,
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
            .with_access_policy(crate::conversation_test_support::access_policy()),
    );
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(provider.clone()))),
            storage: match &listing {
                Some(index) => Arc::new(crate::application::ListingStorage::new(
                    storage.clone(),
                    index.clone(),
                )),
                None => storage.clone(),
            },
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
    if let Some(index) = listing {
        service.bind_artifact_listing(index);
    }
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
        metadata,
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
    let tools = ConversationTools::new(std::sync::Arc::new(
        nessa_protocol::agents::AgentRegistry::compiled(),
    ));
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
    let plan = fixture.folder.path().join("out/plan.txt");

    fs::write(&plan, b"# Plan v1\n").unwrap();
    let first = tools
        .call("publish_file", json!({"path": "out/plan.txt"}))
        .await;
    assert_eq!(first["isError"], false, "{first}");
    assert_eq!(first["structuredContent"]["name"], "plan.txt");
    assert_eq!(first["structuredContent"]["mediaType"], "text/plain");
    assert_eq!(first["structuredContent"]["kept"], "held");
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
    assert_eq!(second["structuredContent"]["kept"], "held", "{second}");
    assert_eq!(
        outputs(&fixture).await,
        [("plan.txt".to_owned(), digest(b"# Plan v2\n"))]
    );

    fs::write(&plan, b"# Plan v1\n").unwrap();
    let third = tools
        .call("publish_file", json!({"path": "out/plan.txt"}))
        .await;
    assert_eq!(third["structuredContent"]["kept"], "alreadyHeld", "{third}");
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
    fixture.attachments.held.hold(
        "org",
        &fixture.source.to_string(),
        b"<p>one</p>",
        "text/html",
    );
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
    fixture.attachments.held.hold(
        "org",
        &fixture.source.to_string(),
        b"# Plan\n\nOne.\n",
        "text/markdown",
    );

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
    let live = fixture
        .service
        .resolve(&fixture.source, &caller("read"))
        .await
        .unwrap();
    let snapshot = live.agent.session_manager().snapshot().await.unwrap();
    let newest = snapshot.artifacts.last().unwrap();
    assert_eq!(newest.replaced.as_ref().unwrap().overridden(), &[1]);
    fixture.attachments.held.hold(
        "org",
        &fixture.source.to_string(),
        b"# Plan\n\nTwo.\n",
        "text/markdown",
    );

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
    fixture.attachments.held.hold(
        "org",
        &fixture.source.to_string(),
        b"# Plan\n\nOne.\n\nTwo.\n",
        "text/markdown",
    );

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
    fixture.attachments.held.hold(
        "org",
        &fixture.source.to_string(),
        b"# Plan\n\nOne.\n\nTwo, said the agent.\n",
        "text/markdown",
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
    fixture
        .attachments
        .held
        .hold("org", &fixture.source.to_string(), &body, "text/markdown");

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
async fn a_revise_answers_its_retry_once_and_a_refused_one_lets_its_upload_go() {
    use crate::application::{ArtifactRevise, ConversationError};
    use nessa_sdk::application::agent_execution::sessions::ArtifactId;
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

    let mine = upload(b"# Plan\n\nmine\n").await;
    let written = fixture
        .service
        .revise(fixture.source.clone(), caller("revise-1"), ask(&mine, 1))
        .await
        .unwrap();
    assert_eq!((written.recorded.id, written.recorded.version), (id, 2));
    assert_eq!(written.change, 2);
    let again = fixture
        .service
        .revise(fixture.source.clone(), caller("revise-1"), ask(&mine, 1))
        .await
        .unwrap();
    assert_eq!(again, written);
    assert!(held(&mine));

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
    assert!(held(&mine));

    let listing = fixture
        .service
        .artifact_versions(
            &fixture.source,
            &caller("read"),
            crate::application::CommentReader::Checked,
            &id,
        )
        .await
        .unwrap();
    assert_eq!(listing.versions.len(), 2);
    let stranger = crate::application::ConversationCaller {
        principal_id: PrincipalId::new("stranger").unwrap(),
        ..caller("read")
    };
    assert!(matches!(
        fixture
            .service
            .artifact_versions(
                &fixture.source,
                &stranger,
                crate::application::CommentReader::Checked,
                &id,
            )
            .await,
        Err(ConversationError::NotFound)
    ));

    fixture
        .service
        .unpublish(fixture.source.clone(), caller("write"), id)
        .await
        .unwrap();
    let after = fixture
        .service
        .revise(fixture.source.clone(), caller("revise-1"), ask(&mine, 1))
        .await
        .unwrap();
    assert_eq!(after.recorded, written.recorded);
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
    fixture
        .attachments
        .held
        .hold("org", &fixture.source.to_string(), &body, "text/markdown");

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
    use crate::application::{CommentAsk, CommentReader};
    use nessa_artifacts::domain::{CommentAuthorKind, CommentText};
    use nessa_sdk::application::agent_execution::sessions::ArtifactId;
    let fixture = published().await;
    let comments = tempfile::tempdir().unwrap();
    nessa_local_storage::create_directory(&comments.path().join("private")).unwrap();
    fixture.service.bind_artifact_comments(Arc::new(
        crate::infrastructure::artifact_comments::SqlArtifactComments::new(
            nessa_sql::SqlStore::sqlite(
                &comments.path().join("private/comments.sqlite3"),
                crate::infrastructure::artifact_comments::SCHEMA,
                nessa_sql::Epoch::new(1).unwrap(),
            )
            .unwrap(),
        ),
    ));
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
        .service
        .write_artifact_comment(
            fixture.source.clone(),
            caller("comment"),
            caller("comment"),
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
        .service
        .artifact_comments(
            fixture.source.clone(),
            caller("read"),
            CommentReader::Checked,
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
            .service
            .artifact_comments(
                fixture.source.clone(),
                caller("read"),
                CommentReader::Checked,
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
        .service
        .write_artifact_comment(
            fixture.source.clone(),
            caller("gone-comment"),
            caller("gone-comment"),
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
        .service
        .unpublish(fixture.source.clone(), caller("write"), gone_artifact)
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
    assert_eq!(ended, "temporarily_unavailable");
    let late = tools.call("reply_to_artifact_comment", reply.clone()).await;
    assert_eq!(refused(&late), ended);
    assert_eq!(
        reply_count().await,
        1,
        "a reply after its turn ended writes nothing"
    );
}

fn bind_comments(fixture: &Published) -> tempfile::TempDir {
    let comments = tempfile::tempdir().unwrap();
    nessa_local_storage::create_directory(&comments.path().join("private")).unwrap();
    fixture.service.bind_artifact_comments(Arc::new(
        crate::infrastructure::artifact_comments::SqlArtifactComments::new(
            nessa_sql::SqlStore::sqlite(
                &comments.path().join("private/comments.sqlite3"),
                crate::infrastructure::artifact_comments::SCHEMA,
                nessa_sql::Epoch::new(1).unwrap(),
            )
            .unwrap(),
        ),
    ));
    comments
}

#[cfg(unix)]
#[tokio::test]
async fn an_edit_for_a_comment_thread_records_the_thread_while_the_store_holds_it() {
    use crate::application::CommentAsk;
    use nessa_artifacts::domain::CommentText;
    use nessa_sdk::application::agent_execution::sessions::ArtifactId;
    let fixture = published().await;
    let _comments = bind_comments(&fixture);
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    fs::write(fixture.folder.path().join("plan.md"), b"# Plan\n\nOne.\n").unwrap();
    let first = tools.call("publish_file", json!({"path": "plan.md"})).await;
    let id = structured(&first)["artifactId"]
        .as_str()
        .unwrap()
        .to_owned();
    let artifact = ArtifactId::parse(&id).unwrap();
    let hold = |bytes: &[u8]| {
        fixture
            .attachments
            .held
            .hold("org", &fixture.source.to_string(), bytes, "text/markdown")
    };
    hold(b"# Plan\n\nOne.\n");
    let thread = fixture
        .service
        .write_artifact_comment(
            fixture.source.clone(),
            caller("comment"),
            caller("comment"),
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
    let newest = || async {
        let live = fixture
            .service
            .resolve(&fixture.source, &caller("read"))
            .await
            .unwrap();
        let snapshot = live.agent.session_manager().snapshot().await.unwrap();
        snapshot.artifacts.last().unwrap().clone()
    };
    assert_eq!(newest().await.version, 2);
    assert_eq!(newest().await.comment, Some(thread.as_artifact_id()));
    hold(b"# Plan\n\nOne, and more.\n");

    let unknown = tools
        .call(
            "edit_artifact",
            json!({"artifactId": id, "commentId": "0".repeat(32), "edits": [{"old": "more", "new": "less"}]}),
        )
        .await;
    assert_eq!(refused(&unknown), "comment_target_gone");
    assert_eq!(newest().await.version, 2, "a refused edit records nothing");

    fixture
        .service
        .write_artifact_comment(
            fixture.source.clone(),
            caller("resolve"),
            caller("resolve"),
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
    hold(b"# Plan\n\nOne, and most.\n");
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
    use crate::application::{ArtifactsPage, CommentAsk};
    use nessa_artifacts::domain::CommentText;
    use nessa_sdk::application::agent_execution::sessions::ArtifactId;
    let fixture = published().await;
    let _comments = bind_comments(&fixture);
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
            .service
            .write_artifact_comment(
                fixture.source.clone(),
                caller(text),
                caller(text),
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
    use crate::application::SubmittedArtifact;
    use nessa_sdk::application::agent_execution::sessions::ArtifactId;
    use nessa_sdk::domain::agent_execution::prompts::ArtifactShown;
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    fs::write(fixture.folder.path().join("plan.md"), b"# Plan\n\nOne.\n").unwrap();
    let first = tools.call("publish_file", json!({"path": "plan.md"})).await;
    let id = structured(&first)["artifactId"]
        .as_str()
        .unwrap()
        .to_owned();
    fixture.attachments.held.hold(
        "org",
        &fixture.source.to_string(),
        b"# Plan\n\nOne.\n",
        "text/markdown",
    );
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
        .service
        .unpublish(
            fixture.source.clone(),
            caller("delete"),
            ArtifactId::parse(&id).unwrap(),
        )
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
        .resolve(&fixture.source, &caller("read"))
        .await
        .unwrap();
    let snapshot = live.agent.session_manager().snapshot().await.unwrap();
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
    use crate::application::{CommentAsk, ConversationError, SubmittedArtifact};
    use nessa_artifacts::domain::CommentText;
    use nessa_sdk::application::agent_execution::sessions::ArtifactId;
    let fixture = published().await;
    let _comments = bind_comments(&fixture);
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
        .service
        .write_artifact_comment(
            fixture.source.clone(),
            caller("comment"),
            caller("comment"),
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
        .service
        .unpublish(
            fixture.source.clone(),
            caller("delete"),
            ArtifactId::parse(&id).unwrap(),
        )
        .await
        .unwrap();
    let retried = send("asked", ask(&id, &thread)).await.unwrap();
    assert_eq!(
        retried.execution_id, admitted.execution_id,
        "a retry is answered as it was"
    );
}

fn listed(path: &std::path::Path, conversation: &ConversationId) -> Vec<(String, i64, i64)> {
    let connection = nessa_local_database::rusqlite::Connection::open(path).unwrap();
    let mut statement = connection
        .prepare(
            "SELECT name, version, seq FROM artifact_listing WHERE conversation = ?1 \
             ORDER BY seq DESC",
        )
        .unwrap();
    statement
        .query_map([conversation.to_string()], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

#[tokio::test]
async fn spec_library_001_a_publish_a_new_version_and_an_unpublish_reach_the_listing_through_the_drain(
) {
    use crate::application::{ArtifactListingIndex, ArtifactListingStore, Replaced};
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("data");
    nessa_local_storage::create_directory(&private).unwrap();
    let path = private.join("artifact-listing.sqlite3");
    let store = Arc::new(crate::infrastructure::LocalArtifactListing::open(&path).unwrap());
    let index = ArtifactListingIndex::new(store.clone(), Box::new(|| false));
    let fixture = published_with(Some(index.clone())).await;
    let chat = fixture.source.to_string();
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;

    fs::write(fixture.folder.path().join("page.html"), b"<p>one</p>").unwrap();
    let first = tools
        .call("publish_file", json!({"path": "page.html"}))
        .await;
    assert_eq!(first["isError"], false, "{first}");
    assert!(
        store.owed_token(&chat).await.unwrap().is_some(),
        "the publish marked its chat owed"
    );
    assert!(
        listed(&path, &fixture.source).is_empty(),
        "nothing is listed before the drain"
    );
    assert_eq!(
        fixture.service.drain_listing(&index, &chat).await.unwrap(),
        Replaced::Cleared
    );
    assert_eq!(
        listed(&path, &fixture.source),
        [("page.html".to_owned(), 1, 1)]
    );
    assert_eq!(store.owed_token(&chat).await.unwrap(), None);

    assert_eq!(
        fixture.service.drain_listing(&index, &chat).await.unwrap(),
        Replaced::Cleared
    );
    assert_eq!(
        listed(&path, &fixture.source),
        [("page.html".to_owned(), 1, 1)]
    );

    fs::write(fixture.folder.path().join("notes.md"), b"# notes").unwrap();
    let notes = tools
        .call("publish_file", json!({"path": "notes.md"}))
        .await;
    assert_eq!(notes["isError"], false, "{notes}");
    fs::write(fixture.folder.path().join("page.html"), b"<p>two</p>").unwrap();
    fixture.attachments.held.hold(
        "org",
        &fixture.source.to_string(),
        b"<p>one</p>",
        "text/html",
    );
    let second = tools
        .call(
            "publish_file",
            json!({
                "path": "page.html",
                "artifactId": first["structuredContent"]["artifactId"],
                "baseVersion": 1,
                "replace": true,
            }),
        )
        .await;
    assert_eq!(second["structuredContent"]["version"], 2, "{second}");
    fixture.service.drain_listing(&index, &chat).await.unwrap();
    assert_eq!(
        listed(&path, &fixture.source),
        [
            ("page.html".to_owned(), 2, 3),
            ("notes.md".to_owned(), 1, 2),
        ],
        "each changed head takes the next seq, in the order the snapshot published them"
    );

    let artifact = nessa_sdk::application::agent_execution::sessions::ArtifactId::parse(
        first["structuredContent"]["artifactId"].as_str().unwrap(),
    )
    .unwrap();
    fixture
        .service
        .unpublish(fixture.source.clone(), caller("write"), artifact)
        .await
        .unwrap();
    assert!(
        store.owed_token(&chat).await.unwrap().is_some(),
        "an unpublish marks owed"
    );
    fixture.service.drain_listing(&index, &chat).await.unwrap();
    assert_eq!(
        listed(&path, &fixture.source),
        [("notes.md".to_owned(), 1, 2)],
        "the unpublished artifact's row is gone and the unchanged one keeps its seq"
    );
    let _ = release.send(());
}

#[tokio::test]
async fn spec_library_002_a_deferred_restore_marks_its_chat_owed_before_it_merges() {
    use crate::application::{ArtifactListingIndex, ArtifactListingStore, OpenPreparation};
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("data");
    nessa_local_storage::create_directory(&private).unwrap();
    let path = private.join("artifact-listing.sqlite3");
    let store = Arc::new(crate::infrastructure::LocalArtifactListing::open(&path).unwrap());
    let index = ArtifactListingIndex::new(store.clone(), Box::new(|| false));
    let fixture = published_with(Some(index.clone())).await;
    fixture.service.bind_artifact_listing(index.clone());
    let chat = fixture.source.to_string();

    struct Merge {
        listing: std::path::PathBuf,
        owed_when_merged: Arc<std::sync::Mutex<Option<Option<i64>>>>,
    }
    impl OpenPreparation for Merge {
        fn prepare(&self, conversation_id: &str) -> Result<(), ConversationError> {
            let connection =
                nessa_local_database::rusqlite::Connection::open(&self.listing).unwrap();
            let token =
                nessa_local_database::rusqlite::OptionalExtension::optional(connection.query_row(
                    "SELECT token FROM artifact_owed WHERE conversation = ?1",
                    [conversation_id],
                    |row| row.get::<_, i64>(0),
                ))
                .unwrap();
            *self.owed_when_merged.lock().unwrap() = Some(token);
            Ok(())
        }
    }
    let owed_when_merged = Arc::new(std::sync::Mutex::new(None));
    fixture.service.set_open_preparation(Arc::new(Merge {
        listing: path.clone(),
        owed_when_merged: owed_when_merged.clone(),
    }));
    assert_eq!(store.owed_token(&chat).await.unwrap(), None);

    fixture
        .service
        .run_open_preparation(&fixture.source)
        .await
        .unwrap();

    assert!(
        matches!(*owed_when_merged.lock().unwrap(), Some(Some(_))),
        "the chat was owed before the merge wrote its history"
    );
    assert!(
        store.owed_token(&chat).await.unwrap().is_some(),
        "the mark stays until the drain lists what the merge brought"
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
        identity["structuredContent"]["conversationId"],
        fixture.source.to_string(),
        "{identity}"
    );
    assert_eq!(identity["structuredContent"]["activeExecutionId"], "turn");
    let invalid = tools
        .call("whoami", json!({"conversationId":id().to_string()}))
        .await;
    assert_eq!(invalid["isError"], true);
    let page = tools
        .call("read_transcript", json!({"includeTools":true}))
        .await;
    assert_eq!(page["isError"], false, "{page}");
    assert_eq!(
        page["structuredContent"]["rootConversationId"],
        fixture.source.to_string()
    );
    let found = tools
        .call("search_transcript", json!({"query":"ACTIVE"}))
        .await;
    assert_eq!(
        found["structuredContent"]["turns"][0]["said"], "active",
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
#[tokio::test]
async fn spec_dhlp_001_the_helper_reads_the_start_of_an_artifact_and_says_when_it_is_cut() {
    use crate::application::ConversationSummaries;
    use crate::domain::{Conversation, ConversationRole, Creation};
    use nessa_auth::domain::{Owner, PrincipalId};
    use nessa_protocol::agents::AgentId;
    use nessa_protocol::conversation::domain::{ConversationApprovalMode, ConversationModelId};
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
        fixture.attachments.held.hold(
            "org",
            &fixture.source.to_string(),
            text.as_bytes(),
            "text/plain",
        );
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
