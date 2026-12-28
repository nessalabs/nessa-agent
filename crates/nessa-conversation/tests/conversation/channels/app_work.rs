use super::*;

#[tokio::test]
async fn spec_plugin_016_an_apps_project_chats_count_as_its_own_work() {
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
            caller("person", "own"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    for name in ["first", "second"] {
        fixture
            .service
            .create(
                new_id(),
                caller(app.as_str(), name),
                RequestedConversation {
                    channel: Some(project.id().clone()),
                    ..RequestedConversation::default()
                },
            )
            .await
            .unwrap();
    }
    let activity = fixture
        .service
        .principal_activity(&caller(app.as_str(), "activity"))
        .await
        .unwrap();
    assert_eq!(activity.kept, 2);
    let other = fixture
        .service
        .principal_activity(&caller("app:person:tasks", "activity"))
        .await
        .unwrap();
    assert_eq!(other.kept, 0);
}

#[tokio::test]
async fn spec_plugin_016_an_app_starts_and_acts_on_a_chat_in_its_own_project() {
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
    let id = new_id();
    fixture
        .service
        .create(
            id.clone(),
            caller(app.as_str(), "create"),
            RequestedConversation {
                channel: Some(project.id().clone()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();
    fixture
        .service
        .submit(
            id.clone(),
            caller(app.as_str(), "say"),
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
    fixture
        .service
        .read(id.clone(), caller(app.as_str(), "read"))
        .await
        .unwrap();
    fixture
        .service
        .read(id.clone(), caller("person", "read"))
        .await
        .unwrap();
    assert!(matches!(
        fixture
            .service
            .read(id.clone(), caller("app:person:tasks", "read"))
            .await,
        Err(ConversationError::NotFound)
    ));
    assert!(matches!(
        fixture
            .service
            .create(
                new_id(),
                caller("app:person:tasks", "create"),
                RequestedConversation {
                    channel: Some(project.id().clone()),
                    ..RequestedConversation::default()
                },
            )
            .await,
        Err(ConversationError::ChannelNotFound)
    ));
}

#[tokio::test]
async fn spec_plugin_016_an_app_cannot_act_on_a_chat_outside_its_project() {
    let fixture = Fixture::new();
    let plain = fixture.channel("request-1", None).await;
    let id = new_id();
    fixture
        .service
        .create(
            id.clone(),
            caller("person", "create"),
            RequestedConversation {
                channel: Some(plain.id().clone()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();
    assert!(matches!(
        fixture
            .service
            .read(id, caller("app:person:notes", "read"))
            .await,
        Err(ConversationError::NotFound)
    ));
}

#[tokio::test]
async fn spec_plugin_016_a_workflows_step_the_app_began_counts_as_its_work() {
    let fixture = Fixture::new();
    let app = PrincipalId::new("app:person:notes").unwrap();
    let project = app_project(&fixture, &app).await;
    fixture.service.shutdown().await.unwrap();
    let fixture = fixture.restarted_with_wiring(|_, _, wiring| {
        wiring.principal_admission = Some(Arc::new(AppKeeps(1)));
        wiring.app_holdings = Some(Arc::new(InstalledIn(project.id().clone())));
    });
    let step = new_id();
    let asked = RequestedConversation {
        begun_by: Some(app.clone()),
        ..RequestedConversation::default()
    };
    let by_a_workflow = ConversationCaller {
        surface_id: "workflow:refunds".into(),
        ..caller("person", "open")
    };
    let made = fixture.service.create(step.clone(), by_a_workflow, asked);
    made.await.unwrap();
    let kept = fixture.service.channel_id_of(&step).await.unwrap();
    assert_eq!(kept.as_ref(), Some(project.id()));
    let activity = caller(app.as_str(), "activity");
    let activity = fixture.service.principal_activity(&activity).await.unwrap();
    assert_eq!(activity.kept, 1);
    assert!(matches!(
        create_in(&fixture, app.as_str(), Some(&project)).await,
        Err(ConversationError::PrincipalLimitReached)
    ));
}

#[tokio::test]
async fn spec_plugin_016_chats_in_an_apps_project_count_toward_what_the_app_may_keep() {
    let fixture = Fixture::with_wiring(|_, _, wiring| {
        wiring.principal_admission = Some(Arc::new(AppKeeps(2)));
    });
    let app = PrincipalId::new("app:person:notes").unwrap();
    let project = app_project(&fixture, &app).await;
    let by_app = create_in(&fixture, app.as_str(), Some(&project))
        .await
        .unwrap();
    create_in(&fixture, "person", None).await.unwrap();
    assert_eq!(
        fixture
            .service
            .principal_activity(&caller(app.as_str(), "activity"))
            .await
            .unwrap(),
        crate::application::PrincipalActivity { kept: 1, busy: 0 }
    );
    create_in(&fixture, "person", Some(&project)).await.unwrap();
    for channel in [Some(&project), None] {
        assert!(matches!(
            create_in(&fixture, app.as_str(), channel).await,
            Err(ConversationError::PrincipalLimitReached)
        ));
    }
    assert_eq!(
        fixture
            .service
            .principal_activity(&caller(app.as_str(), "activity"))
            .await
            .unwrap()
            .kept,
        2
    );
    let erasing = caller(app.as_str(), "erase");
    fixture.service.fence_principal(&erasing).await;
    assert_eq!(fixture.service.delete_principal(&erasing).await.unwrap(), 0);
    fixture
        .service
        .read(by_app, caller("person", "read"))
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_plugin_016_work_a_restart_left_in_an_apps_project_chat_is_counted_and_stopped() {
    use nessa_agent_ports::agent_execution::providers::{
        CleanupReport, CloseOutcome, ExecutionReport, ObservationFailure, ObservationFailureCause,
        ProviderExecutionReply, ProviderSessionState,
    };
    let backoff = crate::application::FailureBackoff {
        first: std::time::Duration::ZERO,
        most: std::time::Duration::ZERO,
        attempts: 8,
    };
    let fixture = Fixture::with_wiring(|_, metadata, wiring| {
        wiring.unfinished_turns = Some(crate::application::UnfinishedTurnsWiring {
            marks: metadata.clone(),
            backoff,
        });
        wiring.principal_admission = Some(Arc::new(AppKeeps(10)));
    });
    let app = PrincipalId::new("app:person:notes").unwrap();
    let project = app_project(&fixture, &app).await;
    let id = create_in(&fixture, app.as_str(), Some(&project))
        .await
        .unwrap();
    let error = nessa_agent_ports::agent_execution::agents::AgentError::Deadline;
    *fixture.source.factory.execution_reply.lock().unwrap() =
        Some(ProviderExecutionReply::Finished(ExecutionReport::new(
            Some(Err(error.clone())),
            None,
            ProviderSessionState::CleanupReported(CleanupReport::confirmed(CloseOutcome {
                forced: false,
            })),
        )));
    *fixture
        .source
        .factory
        .execution_observation_failure
        .lock()
        .unwrap() = Some(ObservationFailure::new(
        error,
        ObservationFailureCause::ExecutionFailed,
    ));
    fixture
        .service
        .submit(
            id.clone(),
            caller(app.as_str(), "work"),
            "work".to_owned(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "Refactor the parser".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    let owed = |fixture: &Fixture| {
        let metadata = fixture.metadata.clone();
        let id = id.clone();
        async move {
            crate::application::UnfinishedTurns::marked(metadata.as_ref())
                .await
                .unwrap()
                .iter()
                .any(|mark| mark.conversation_id == id && mark.failures > 0)
        }
    };
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while !owed(&fixture).await {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the failed turn is owed a retry");
    fixture.service.shutdown().await.unwrap();

    let fixture = fixture.restarted_with_wiring(|_, metadata, wiring| {
        wiring.unfinished_turns = Some(crate::application::UnfinishedTurnsWiring {
            marks: metadata.clone(),
            backoff,
        });
        wiring.principal_admission = Some(Arc::new(AppKeeps(10)));
    });
    let watching = caller(app.as_str(), "activity");
    let activity = || fixture.service.principal_activity(&watching);
    assert_eq!(
        activity().await.unwrap(),
        crate::application::PrincipalActivity { kept: 1, busy: 1 }
    );
    assert_eq!(
        fixture
            .service
            .stop_principal(&caller(app.as_str(), "stop"))
            .await
            .unwrap(),
        1
    );
    assert_eq!(activity().await.unwrap().busy, 0);
    assert!(!owed(&fixture).await);
    fixture
        .service
        .read(id, caller("person", "read"))
        .await
        .unwrap();
}

#[tokio::test]
async fn spec_plugin_016_work_the_person_starts_in_an_apps_project_after_its_gate_is_seeded_is_counted_and_stopped(
) {
    use nessa_agent_ports::agent_execution::providers::{
        CleanupReport, CloseOutcome, ExecutionReport, ObservationFailure, ObservationFailureCause,
        ProviderExecutionReply, ProviderSessionState,
    };
    let backoff = crate::application::FailureBackoff {
        first: std::time::Duration::from_secs(3600),
        most: std::time::Duration::from_secs(3600),
        attempts: 8,
    };
    let fixture = Fixture::with_wiring(|_, metadata, wiring| {
        wiring.unfinished_turns = Some(crate::application::UnfinishedTurnsWiring {
            marks: metadata.clone(),
            backoff,
        });
        wiring.principal_admission = Some(Arc::new(AppKeeps(10)));
    });
    let app = PrincipalId::new("app:person:notes").unwrap();
    let project = app_project(&fixture, &app).await;
    let watching = caller(app.as_str(), "activity");
    assert_eq!(
        fixture
            .service
            .principal_activity(&watching)
            .await
            .unwrap()
            .busy,
        0
    );
    let id = create_in(&fixture, "person", Some(&project)).await.unwrap();
    let error = nessa_agent_ports::agent_execution::agents::AgentError::Deadline;
    *fixture.source.factory.execution_reply.lock().unwrap() =
        Some(ProviderExecutionReply::Finished(ExecutionReport::new(
            Some(Err(error.clone())),
            None,
            ProviderSessionState::CleanupReported(CleanupReport::confirmed(CloseOutcome {
                forced: false,
            })),
        )));
    *fixture
        .source
        .factory
        .execution_observation_failure
        .lock()
        .unwrap() = Some(ObservationFailure::new(
        error,
        ObservationFailureCause::ExecutionFailed,
    ));
    fixture
        .service
        .submit(
            id.clone(),
            caller("person", "work"),
            "work".to_owned(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "Refactor the parser".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    let owed = |fixture: &Fixture| {
        let metadata = fixture.metadata.clone();
        let id = id.clone();
        async move {
            crate::application::UnfinishedTurns::marked(metadata.as_ref())
                .await
                .unwrap()
                .iter()
                .any(|mark| mark.conversation_id == id && mark.failures > 0)
        }
    };
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while !owed(&fixture).await {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the failed turn is owed a retry");
    assert_eq!(
        fixture
            .service
            .principal_activity(&watching)
            .await
            .unwrap()
            .busy,
        1
    );
    assert_eq!(
        fixture
            .service
            .stop_principal(&caller(app.as_str(), "stop"))
            .await
            .unwrap(),
        1
    );
}
