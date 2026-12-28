use super::*;

#[cfg(unix)]
#[tokio::test]
async fn spec_plugin_010_an_app_saves_an_artifact_for_the_person_in_a_chat_made_for_it() {
    let held = nessa_attachments::test_support::Fixture::new(
        nessa_attachments::application::AttachmentLimits::default(),
    );
    let fixture = Fixture::holding(Arc::new(crate::attachments::ConversationHolds::new(
        held.service.clone(),
        held.reads(),
    )));
    let app = PrincipalId::new("app:person:notes").unwrap();
    let app_id = || nessa_types::app_identity::ExtensionAppId::new("notes").unwrap();
    let save = |person: &str, content: &[u8]| crate::application::AppArtifactSave {
        app: app_id(),
        person: PrincipalId::new(person).unwrap(),
        name: "Cells study sheet.md".into(),
        media_type: "text/markdown".into(),
        content: content.to_vec(),
    };
    let project = app_project(&fixture, &app).await;
    let chat = create_in(&fixture, app.as_str(), Some(&project))
        .await
        .unwrap();
    held.ownership.give(&chat.to_string(), "org", "person");

    let written = fixture
        .service
        .save_for_app(
            chat.clone(),
            caller(app.as_str(), "save-1"),
            save("person", b"# Cells\n"),
        )
        .await
        .unwrap();
    assert_eq!(written.version, 1);
    let again = nessa_artifacts::application::Written {
        added: false,
        ..written.clone()
    };
    let list = fixture
        .service
        .list(caller("person", "list"), false)
        .await
        .unwrap();
    assert_eq!(list.conversations.len(), 1);
    assert_eq!(list.conversations[0].conversation_id, chat.to_string());
    assert_eq!(
        list.conversations[0].title.as_deref(),
        Some("Cells study sheet.md")
    );
    let listing = fixture
        .artifacts
        .artifact_versions(
            &nessa_chat_artifacts::ArtifactReach::Chat(
                chat.clone(),
                nessa_chat_artifacts::CommentReader::Checked,
            ),
            &nessa_chat_ports::ChatCaller::from(&caller("person", "read")),
            &written.id,
        )
        .await
        .unwrap();
    assert_eq!(listing.versions.len(), 1);
    let record = &listing.versions[0];
    assert_eq!(
        record.source,
        nessa_agent_ports::agent_execution::sessions::ArtifactSource::App { app: app_id() }
    );
    assert_eq!(record.author.principal_id(), "person");
    assert_eq!(record.file.media_type().as_str(), "text/markdown");
    assert_eq!(record.file.size(), 8);
    assert_eq!(
        fixture
            .service
            .save_for_app(
                chat.clone(),
                caller(app.as_str(), "save-1"),
                save("person", b"# Cells\n")
            )
            .await
            .unwrap(),
        again
    );

    crate::application::ConversationSummaries::erase(fixture.metadata.as_ref(), &chat)
        .await
        .unwrap();
    for title in ["Cells study sheet.md", "Renamed"] {
        assert_eq!(
            fixture
                .service
                .save_for_app(
                    chat.clone(),
                    caller(app.as_str(), "save-1"),
                    save("person", b"# Cells\n"),
                )
                .await
                .unwrap(),
            again
        );
        let listed = fixture
            .service
            .list(caller("person", "list-again"), false)
            .await
            .unwrap();
        assert_eq!(listed.conversations[0].title.as_deref(), Some(title));
        fixture
            .service
            .rename(
                chat.clone(),
                caller("person", "rename"),
                nessa_session_view::domain::ConversationTitle::new("Renamed").unwrap(),
            )
            .await
            .unwrap();
    }

    let other = PrincipalId::new("app:person:other").unwrap();
    assert!(fixture
        .service
        .save_for_app(
            chat.clone(),
            caller(other.as_str(), "save-2"),
            save("person", b"x")
        )
        .await
        .is_err());
    assert!(fixture
        .service
        .save_for_app(
            chat.clone(),
            caller(app.as_str(), "save-3"),
            save("someone", b"x")
        )
        .await
        .is_err());
    assert!(matches!(
        fixture
            .service
            .save_for_app(chat.clone(), caller(app.as_str(), "save-4"), {
                let mut big = save("person", b"");
                big.content = vec![b'a'; crate::application::MAX_APP_ARTIFACT_BYTES + 1];
                big
            })
            .await,
        Err(ConversationError::InvalidInput)
    ));
    let plain = create_in(&fixture, "person", None).await.unwrap();
    held.ownership.give(&plain.to_string(), "org", "person");
    assert!(fixture
        .service
        .save_for_app(plain, caller(app.as_str(), "save-5"), save("person", b"x"))
        .await
        .is_err());
    assert_eq!(
        fixture
            .artifacts
            .artifact_versions(
                &nessa_chat_artifacts::ArtifactReach::Chat(
                    chat.clone(),
                    nessa_chat_artifacts::CommentReader::Checked
                ),
                &nessa_chat_ports::ChatCaller::from(&caller("person", "read")),
                &written.id
            )
            .await
            .unwrap()
            .versions
            .len(),
        1
    );

    held.ownership.give(&chat.to_string(), "org", "owner");
    let mine = held
        .upload(&chat.to_string(), b"# Cells\n\nmine\n", "text/markdown")
        .await;
    held.held.hold(
        "org",
        &chat.to_string(),
        b"# Cells\n\nmine\n",
        "text/markdown",
    );
    held.ownership.give(&chat.to_string(), "org", "person");
    let revised = fixture
        .service
        .revise(
            chat.clone(),
            caller("person", "save-1"),
            crate::application::ArtifactRevise {
                artifact: written.id,
                base_version: 1,
                digest: mine.digest().to_string(),
                size: mine.size(),
                replace: false,
            },
        )
        .await
        .unwrap();
    assert_eq!((revised.id, revised.version), (written.id, 2));
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_plugin_010_a_governed_app_saves_into_a_chat_it_creates_and_not_once_fenced() {
    let held = nessa_attachments::test_support::Fixture::new(
        nessa_attachments::application::AttachmentLimits::default(),
    );
    let fixture = Fixture::holding_with_wiring(
        Arc::new(crate::attachments::ConversationHolds::new(
            held.service.clone(),
            held.reads(),
        )),
        |_, _, wiring| {
            wiring.principal_admission = Some(Arc::new(AppKeeps(10)));
        },
    );
    let app = PrincipalId::new("app:person:notes").unwrap();
    let project = app_project(&fixture, &app).await;
    let save = |content: &[u8]| crate::application::AppArtifactSave {
        app: nessa_types::app_identity::ExtensionAppId::new("notes").unwrap(),
        person: PrincipalId::new("person").unwrap(),
        name: "Cells study sheet.md".into(),
        media_type: "text/markdown".into(),
        content: content.to_vec(),
    };
    let requested = || RequestedConversation {
        approval_mode: Some(ConversationApprovalMode::Auto),
        channel: Some(project.id().clone()),
        ..RequestedConversation::default()
    };
    let chat = new_id();
    held.ownership.give(&chat.to_string(), "org", "person");
    let within = std::time::Duration::from_secs(10);

    let written = tokio::time::timeout(
        within,
        fixture.service.save_for_app_in_chat(
            chat.clone(),
            caller(app.as_str(), "artifact-save-chat"),
            requested(),
            caller(app.as_str(), "save-1"),
            save(b"# Cells\n"),
        ),
    )
    .await
    .expect("the save is not held behind its own principal gate")
    .unwrap()
    .unwrap();
    assert_eq!(written.version, 1);

    fixture
        .service
        .fence_principal(&caller(app.as_str(), "erase"))
        .await;
    assert!(matches!(
        tokio::time::timeout(
            within,
            fixture.service.save_for_app_in_chat(
                chat.clone(),
                caller(app.as_str(), "artifact-save-chat"),
                requested(),
                caller(app.as_str(), "save-2"),
                save(b"# Late\n"),
            ),
        )
        .await
        .unwrap(),
        Ok(Err(ConversationError::PrincipalFenced))
    ));
    assert_eq!(
        fixture
            .artifacts
            .artifact_versions(
                &nessa_chat_artifacts::ArtifactReach::Chat(
                    chat.clone(),
                    nessa_chat_artifacts::CommentReader::Checked
                ),
                &nessa_chat_ports::ChatCaller::from(&caller("person", "read")),
                &written.id
            )
            .await
            .unwrap()
            .versions
            .len(),
        1
    );
}

#[cfg(unix)]
#[tokio::test]
async fn spec_plugin_010_the_longest_save_request_is_kept_and_answered_again() {
    let held = nessa_attachments::test_support::Fixture::new(
        nessa_attachments::application::AttachmentLimits::default(),
    );
    let fixture = Fixture::holding(Arc::new(crate::attachments::ConversationHolds::new(
        held.service.clone(),
        held.reads(),
    )));
    let app = PrincipalId::new("app:person:notes").unwrap();
    let project = app_project(&fixture, &app).await;
    let save = || crate::application::AppArtifactSave {
        app: nessa_types::app_identity::ExtensionAppId::new("notes").unwrap(),
        person: PrincipalId::new("person").unwrap(),
        name: "Cells study sheet.md".into(),
        media_type: "text/markdown".into(),
        content: b"# Cells\n".to_vec(),
    };
    let requested = || RequestedConversation {
        approval_mode: Some(ConversationApprovalMode::Auto),
        channel: Some(project.id().clone()),
        ..RequestedConversation::default()
    };
    let chat = new_id();
    held.ownership.give(&chat.to_string(), "org", "person");
    let longest = "r".repeat(crate::domain::Conversation::MAX_CREATOR_CONTEXT_BYTES);
    let attempt = || {
        fixture.service.save_for_app_in_chat(
            chat.clone(),
            caller(app.as_str(), "artifact-save-chat"),
            requested(),
            caller(app.as_str(), &longest),
            save(),
        )
    };

    let first = attempt().await.unwrap().unwrap();
    let again = attempt().await.unwrap().unwrap();
    assert_eq!(first.version, 1);
    assert_eq!(again.id, first.id);
    assert_eq!(again.version, 1);
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_plugin_010_a_save_refused_before_its_chat_says_why_and_leaves_no_chat() {
    use nessa_agent_ports::agent_execution::commands::CreationFailure;
    let held = nessa_attachments::test_support::Fixture::new(
        nessa_attachments::application::AttachmentLimits::default(),
    );
    let fixture = Fixture::holding_with_wiring(
        Arc::new(crate::attachments::ConversationHolds::new(
            held.service.clone(),
            held.reads(),
        )),
        |_, _, wiring| {
            wiring.principal_admission = Some(Arc::new(AppKeeps(0)));
        },
    );
    let app = PrincipalId::new("app:person:notes").unwrap();
    let project = app_project(&fixture, &app).await;
    let save = || crate::application::AppArtifactSave {
        app: nessa_types::app_identity::ExtensionAppId::new("notes").unwrap(),
        person: PrincipalId::new("person").unwrap(),
        name: "Cells study sheet.md".into(),
        media_type: "text/markdown".into(),
        content: b"# Cells\n".to_vec(),
    };
    let requested = || RequestedConversation {
        approval_mode: Some(ConversationApprovalMode::Auto),
        channel: Some(project.id().clone()),
        ..RequestedConversation::default()
    };
    let attempt = |request: &'static str| {
        let chat = new_id();
        held.ownership.give(&chat.to_string(), "org", "person");
        let service = &fixture.service;
        let requested = requested();
        let app = &app;
        async move {
            let answer = service
                .save_for_app_in_chat(
                    chat.clone(),
                    caller(app.as_str(), "artifact-save-chat"),
                    requested,
                    caller(app.as_str(), request),
                    save(),
                )
                .await;
            (chat, answer)
        }
    };

    let (full, answer) = attempt("save-1").await;
    assert!(matches!(
        answer,
        Err(CreationFailure::Target(
            ConversationError::PrincipalLimitReached
        ))
    ));
    for request in ["\n", "   "] {
        let (blank, answer) = attempt(request).await;
        assert!(matches!(
            answer,
            Err(CreationFailure::Target(ConversationError::InvalidInput))
        ));
        assert!(matches!(
            fixture.service.read(blank, caller("person", "read")).await,
            Err(ConversationError::NotFound)
        ));
    }
    assert!(matches!(
        fixture.service.read(full, caller("person", "read")).await,
        Err(ConversationError::NotFound)
    ));
}
