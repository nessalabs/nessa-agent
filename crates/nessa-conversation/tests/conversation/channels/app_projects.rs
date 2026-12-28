use super::*;

#[tokio::test]
async fn spec_plugin_011_deleting_an_apps_project_removes_it_and_only_its_chats() {
    let mut erasers = ProviderSessionErasers::default();
    erasers.register(AgentId::CODEX, Arc::new(Erased));
    let fixture = Fixture::with_erasers(erasers);
    let app = PrincipalId::new("app:person:notes").unwrap();
    let project = fixture
        .service
        .create_channel(
            caller("person", "setup-i1"),
            caller("person", "setup-i1").owner(),
            "setup-i1".into(),
            ChannelRequest {
                made_for: Some(app.clone()),
                ..request(None)
            },
        )
        .await
        .unwrap();
    let other = fixture.channel("request-2", None).await;
    let in_project = |channel: &Channel| RequestedConversation {
        channel: Some(channel.id().clone()),
        ..RequestedConversation::default()
    };
    let (by_app, by_person, elsewhere) = (new_id(), new_id(), new_id());
    for (id, who, channel) in [
        (&by_app, app.as_str(), &project),
        (&by_person, "person", &project),
        (&elsewhere, "person", &other),
    ] {
        fixture
            .service
            .create(id.clone(), caller(who, "create"), in_project(channel))
            .await
            .unwrap();
    }
    let store = fixture.artifact_store.clone();
    for (index, chat) in [&by_app, &by_person, &elsewhere].into_iter().enumerate() {
        let record = crate::application::load_conversation(fixture.metadata.as_ref(), chat)
            .await
            .unwrap()
            .unwrap();
        publish_named(&store, &record, index as u8 + 1).await;
    }
    assert!(matches!(
        fixture
            .service
            .delete_app_project(
                caller("person", "uninstall"),
                project.id(),
                &PrincipalId::new("app:person:tasks").unwrap(),
            )
            .await,
        Err(ConversationError::RequestConflict)
    ));
    assert!(matches!(
        fixture
            .service
            .delete_app_project(caller("someone-else", "uninstall"), project.id(), &app)
            .await,
        Ok(0)
    ));
    assert!(fixture.folders.gone.lock().unwrap().is_empty());
    assert_eq!(
        fixture
            .service
            .delete_app_project(caller("person", "uninstall"), project.id(), &app)
            .await
            .unwrap(),
        2
    );
    for gone in [&by_app, &by_person] {
        assert!(fixture
            .service
            .read(gone.clone(), caller("person", "read"))
            .await
            .is_err());
    }
    fixture
        .service
        .read(elsewhere.clone(), caller("person", "read"))
        .await
        .unwrap();
    let mut left = Vec::new();
    for index in 1..=3 {
        let id = nessa_agent_ports::agent_execution::sessions::ArtifactId::from_bytes([index; 16]);
        left.push(store.artifact(id).await.unwrap().is_some());
    }
    assert_eq!(
        left,
        [false, false, true],
        "the project's artifacts go with it and no others"
    );
    assert!(fixture
        .service
        .channel_for_creation(&caller("person", "x"), Some(project.id()))
        .await
        .is_err());
    assert!(fixture.folders.is_gone(
        &ChannelPath::new(PathBuf::from(absolute(&format!(
            "/data/channels/{}",
            project.id()
        ))))
        .unwrap()
    ));
    assert_eq!(
        fixture
            .service
            .delete_app_project(caller("person", "uninstall"), project.id(), &app)
            .await
            .unwrap(),
        0
    );
}

#[tokio::test]
async fn spec_plugin_003_an_apps_issue_lead_is_the_persons_chat_made_for_the_app() {
    let mut erasers = ProviderSessionErasers::default();
    erasers.register(AgentId::CODEX, Arc::new(Erased));
    let fixture = Fixture::with_erasers(erasers);
    let app = PrincipalId::new("app:person:notes").unwrap();
    let project = app_project(&fixture, &app).await;
    let lead = new_id();
    let store = fixture.service.commands().expect("the creation store");
    fixture
        .service
        .create_command(
            store,
            lead.clone(),
            caller(app.as_str(), "issue-lead-start"),
            RequestedConversation {
                approval_mode: Some(ConversationApprovalMode::Auto),
                channel: Some(project.id().clone()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();
    let stored =
        crate::application::load_conversation(fixture.service.inner.metadata.as_ref(), &lead)
            .await
            .unwrap()
            .expect("the lead is kept");
    assert_eq!(stored.owner(), &caller("person", "x").owner());
    assert_eq!(stored.made_for(), Some(&app));
    fixture
        .service
        .read(lead.clone(), caller("person", "open"))
        .await
        .unwrap();
    assert_eq!(
        fixture
            .service
            .principal_activity(&caller(app.as_str(), "activity"))
            .await
            .unwrap()
            .kept,
        1
    );
    assert!(fixture
        .service
        .delete(lead.clone(), caller(app.as_str(), "issue-lead-delete"))
        .await
        .is_err());
    fixture
        .service
        .read(lead.clone(), caller("person", "open"))
        .await
        .unwrap();
    assert_eq!(
        fixture
            .service
            .delete_app_project(caller("person", "uninstall"), project.id(), &app)
            .await
            .unwrap(),
        1
    );
    assert!(fixture
        .service
        .read(lead, caller("person", "open"))
        .await
        .is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_plugin_003_a_governed_apps_issue_lead_starts_before_its_gate_and_not_once_fenced() {
    use nessa_agent_ports::agent_execution::commands::CreationFailure;
    let fixture = Fixture::with_wiring(|_, _, wiring| {
        wiring.principal_admission = Some(Arc::new(AppKeeps(10)));
    });
    let app = PrincipalId::new("app:person:notes").unwrap();
    let project = app_project(&fixture, &app).await;
    let requested = || RequestedConversation {
        approval_mode: Some(ConversationApprovalMode::Auto),
        channel: Some(project.id().clone()),
        ..RequestedConversation::default()
    };
    let filed = std::sync::atomic::AtomicUsize::new(0);
    let file = || async {
        filed.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    };
    let start = |lead: &ConversationId| caller(app.as_str(), &format!("issue-lead-start-{lead}"));
    let within = std::time::Duration::from_secs(10);
    let lead = new_id();
    let late = new_id();

    tokio::time::timeout(
        within,
        fixture.service.create_then_while_unfenced(
            lead.clone(),
            start(&lead),
            requested(),
            &caller(app.as_str(), "issue-1"),
            file(),
        ),
    )
    .await
    .expect("the issue is not held behind its own lead's gate")
    .unwrap()
    .unwrap();
    assert_eq!(filed.load(std::sync::atomic::Ordering::SeqCst), 1);
    let stored =
        crate::application::load_conversation(fixture.service.inner.metadata.as_ref(), &lead)
            .await
            .unwrap()
            .expect("the lead is kept");
    assert_eq!(stored.made_for(), Some(&app));

    fixture
        .service
        .fence_principal(&caller(app.as_str(), "erase"))
        .await;
    assert!(matches!(
        tokio::time::timeout(
            within,
            fixture.service.create_then_while_unfenced(
                late.clone(),
                start(&late),
                requested(),
                &caller(app.as_str(), "issue-2"),
                file(),
            ),
        )
        .await
        .unwrap(),
        Err(CreationFailure::Target(ConversationError::PrincipalFenced))
    ));
    assert!(matches!(
        tokio::time::timeout(
            within,
            fixture.service.create_then_while_unfenced(
                lead.clone(),
                start(&lead),
                requested(),
                &caller(app.as_str(), "issue-3"),
                file(),
            ),
        )
        .await
        .unwrap(),
        Ok(Err(ConversationError::PrincipalFenced))
    ));
    assert_eq!(filed.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert!(
        crate::application::load_conversation(fixture.service.inner.metadata.as_ref(), &late)
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn spec_plugin_011_a_made_folder_that_stays_is_let_go_on_the_retry() {
    let mut erasers = ProviderSessionErasers::default();
    erasers.register(AgentId::CODEX, Arc::new(Erased));
    let fixture = Fixture::with_erasers(erasers);
    let app = PrincipalId::new("app:person:notes").unwrap();
    let project = fixture
        .service
        .create_channel(
            caller("person", "setup-i1"),
            caller("person", "setup-i1").owner(),
            "setup-i1".into(),
            ChannelRequest {
                made_for: Some(app.clone()),
                ..request(None)
            },
        )
        .await
        .unwrap();
    let folder = ChannelPath::new(PathBuf::from(absolute(&format!(
        "/data/channels/{}",
        project.id()
    ))))
    .unwrap();
    fixture
        .folders
        .holding
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(matches!(
        fixture
            .service
            .delete_app_project(caller("person", "uninstall"), project.id(), &app)
            .await,
        Err(ConversationError::Unavailable)
    ));
    assert!(!fixture.folders.is_gone(&folder));
    assert!(fixture
        .service
        .channel_for_creation(&caller("person", "x"), Some(project.id()))
        .await
        .is_err());
    fixture
        .folders
        .holding
        .store(false, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(
        fixture
            .service
            .delete_app_project(caller("person", "uninstall"), project.id(), &app)
            .await
            .unwrap(),
        0
    );
    assert!(fixture.folders.is_gone(&folder));
}

#[tokio::test]
async fn spec_plugin_011_a_placement_a_failed_create_left_does_not_hold_the_project() {
    let fixture = Fixture::new();
    let app = PrincipalId::new("app:person:notes").unwrap();
    let project = fixture
        .service
        .create_channel(
            caller("person", "setup-i1"),
            caller("person", "setup-i1").owner(),
            "setup-i1".into(),
            ChannelRequest {
                made_for: Some(app.clone()),
                ..request(None)
            },
        )
        .await
        .unwrap();
    fixture
        .service
        .place_in_channel(&new_id(), Some(&project))
        .await
        .unwrap();
    assert_eq!(
        fixture
            .service
            .delete_app_project(caller("person", "uninstall"), project.id(), &app)
            .await
            .unwrap(),
        0
    );
    assert!(fixture
        .service
        .channel_for_creation(&caller("person", "x"), Some(project.id()))
        .await
        .is_err());
}

struct Erased;

impl crate::application::ProviderSessionEraser for Erased {
    fn erase(
        &self,
        _session: nessa_agent_domain::agent_execution::sessions::ExecutionSessionId,
    ) -> ConversationFuture<'_, ProviderSessionErasure> {
        Box::pin(async { Ok(ProviderSessionErasure::Deleted) })
    }
    fn erase_in(
        &self,
        _session: nessa_agent_domain::agent_execution::sessions::ExecutionSessionId,
        _place: AgentPlace,
    ) -> ConversationFuture<'_, ProviderSessionErasure> {
        Box::pin(async { Ok(ProviderSessionErasure::Deleted) })
    }
    fn cleanup_outstanding(&self) -> bool {
        false
    }
}

#[tokio::test]
async fn spec_plugin_011_a_project_whose_chats_are_not_yet_erased_stays_for_a_retry() {
    let fixture = Fixture::new();
    let app = PrincipalId::new("app:person:notes").unwrap();
    let project = fixture
        .service
        .create_channel(
            caller("person", "setup-i1"),
            caller("person", "setup-i1").owner(),
            "setup-i1".into(),
            ChannelRequest {
                made_for: Some(app.clone()),
                ..request(None)
            },
        )
        .await
        .unwrap();
    fixture
        .service
        .create(
            new_id(),
            caller(app.as_str(), "create"),
            RequestedConversation {
                channel: Some(project.id().clone()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();
    assert!(matches!(
        fixture
            .service
            .delete_app_project(caller("person", "uninstall"), project.id(), &app)
            .await,
        Err(ConversationError::Unavailable)
    ));
    fixture
        .service
        .channel_for_creation(&caller("person", "x"), Some(project.id()))
        .await
        .unwrap();
}

#[tokio::test]
async fn spec_plugin_011_deleting_an_apps_project_clears_its_rules_and_decisions() {
    use crate::application::{
        ConversationSummaries, HelperSettingsChange, HelperSettingsKey, RuleChangeOp,
        RuleChangeRequest,
    };

    let mut erasers = ProviderSessionErasers::default();
    erasers.register(AgentId::CODEX, Arc::new(Erased));
    let fixture = Fixture::with_erasers(erasers);
    let org = OrganizationId::new("org").unwrap();
    let person = PrincipalId::new("person").unwrap();
    let app = PrincipalId::new("app:person:notes").unwrap();
    let project = fixture
        .service
        .create_channel(
            caller("person", "setup-i1"),
            caller("person", "setup-i1").owner(),
            "setup-i1".into(),
            ChannelRequest {
                made_for: Some(app.clone()),
                ..request(None)
            },
        )
        .await
        .unwrap();
    let other = fixture.channel("request-2", None).await;
    let chat = new_id();
    fixture
        .service
        .create(
            chat.clone(),
            caller(app.as_str(), "create"),
            RequestedConversation {
                channel: Some(project.id().clone()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();

    for (project_id, text) in [
        (project.id().as_str(), "Keep notes sorted by date"),
        (other.id().as_str(), "Keep other project rule"),
        (ChannelId::DEFAULT, "Keep default project rule"),
    ] {
        fixture
            .service
            .change_rule(
                caller("person", "rule-confirm"),
                RuleChangeRequest {
                    project_id: project_id.to_owned(),
                    op: RuleChangeOp::Confirm,
                    rule_id: None,
                    proposal_id: None,
                    base_rev: None,
                    text: Some(text.to_owned()),
                    source: None,
                },
            )
            .await
            .unwrap();
    }
    fixture
        .service
        .change_rule(
            caller("person", "rule-propose"),
            RuleChangeRequest {
                project_id: project.id().as_str().to_owned(),
                op: RuleChangeOp::Propose,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Proposed note format".to_owned()),
                source: None,
            },
        )
        .await
        .unwrap();
    fixture
        .service
        .set_helper_settings(
            caller("person", "helper-set"),
            Some(project.id().as_str().to_owned()),
            HelperSettingsChange::Set {
                key: HelperSettingsKey::RuleQuestions,
                value: false,
            },
            1,
        )
        .await
        .unwrap();

    assert!(matches!(
        fixture
            .service
            .delete_app_project(
                caller("person", "uninstall"),
                &ChannelId::default_channel(),
                &app,
            )
            .await,
        Err(ConversationError::RequestConflict)
    ));
    assert_eq!(
        fixture
            .service
            .delete_app_project(caller("person", "uninstall"), project.id(), &app)
            .await
            .unwrap(),
        1
    );

    let rules_after = ConversationSummaries::list_project_rules(
        fixture.metadata.as_ref(),
        &org,
        project.id().as_str(),
        "",
        true,
        true,
    )
    .await
    .unwrap();
    assert!(rules_after.is_empty());
    let proposals_after = ConversationSummaries::list_project_rule_proposals(
        fixture.metadata.as_ref(),
        &org,
        Some(project.id().as_str()),
        person.as_str(),
    )
    .await
    .unwrap();
    assert!(proposals_after.is_empty());
    let helper_after = ConversationSummaries::helper_settings(
        fixture.metadata.as_ref(),
        &org,
        &person,
        Some(project.id().as_str()),
    )
    .await
    .unwrap();
    assert_eq!(helper_after.rev, 1);
    assert!(helper_after.own.is_none());
    assert!(helper_after.defaults.rule_questions);

    let other_rules = ConversationSummaries::list_project_rules(
        fixture.metadata.as_ref(),
        &org,
        other.id().as_str(),
        "",
        true,
        true,
    )
    .await
    .unwrap();
    assert_eq!(other_rules.len(), 1);
    let default_rules = ConversationSummaries::list_project_rules(
        fixture.metadata.as_ref(),
        &org,
        ChannelId::DEFAULT,
        person.as_str(),
        true,
        true,
    )
    .await
    .unwrap();
    assert_eq!(default_rules.len(), 1);
}
