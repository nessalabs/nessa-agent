use super::channel::FixedClock;
use super::{fixture, ActualHolding};
use crate::conversation::application::ConversationLimits;
use crate::conversation_test_support::{self, EveryConversationGranted};
use crate::product::{ProductDependencies, ProductRouteState};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::{AudienceId, OrganizationId, Owner, ResourceId};
use nessa_auth_adapters::cedar::CedarPolicyEvaluator;
use nessa_issues::application::{IssueRef, IssuesService};
use nessa_issues::domain::{IssueId, Status};
use nessa_issues::infrastructure::{
    cedar::CedarIssuePolicyEvaluator, LocalIssueStore, SystemWallClock,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use serde_json::{json, Value};
use std::sync::Arc;

async fn request(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    method: &str,
    params: Value,
) -> Result<Value, String> {
    let frame = RequestFrame::new("phone", method, &params).unwrap();
    crate::product::read_access::admit_request(state, session, &frame)
        .await
        .map_err(str::to_owned)?;
    match crate::product::socket::dispatch(state, session, frame).await {
        OutgoingMessage::Response(frame) => match frame.error {
            Some(error) => Err(error.code),
            None => Ok(frame.payload.unwrap()),
        },
        OutgoingMessage::Event(frame) => panic!("unexpected event {}", frame.event),
    }
}

#[tokio::test]
async fn owner_phone_changes_its_owners_tasks_and_nothing_it_is_not_listed_for() {
    let phone = fixture().await;
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let issues = Arc::new(IssuesService::new(
        Arc::new(LocalIssueStore::open(&private.join("issues.sqlite3")).unwrap()),
        Arc::new(CedarIssuePolicyEvaluator::new().unwrap()),
        Arc::new(SystemWallClock),
    ));
    let (_, _, repository, _) = conversation_test_support::fixture(ConversationLimits::default());
    let clock = Arc::new(FixedClock);
    let state = ProductRouteState::new(
        ResourceId::new("gateway").unwrap(),
        OrganizationId::new("org").unwrap(),
        AudienceId::new("gateway").unwrap(),
        ProductDependencies {
            verifier: phone.registry.clone(),
            access: phone.registry.clone(),
            clock: clock.clone(),
            policy: Arc::new(CedarPolicyEvaluator::new().unwrap()),
            owner_phone_purpose: phone.devices.clone(),
            owner_phone_policy: Arc::new(
                nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator::new()
                    .unwrap(),
            ),
            owner_phone_receivers: Some(Arc::new(ActualHolding(phone.receivers.clone()))),
            uptime_clock: clock,
            agents: Arc::new(crate::product::shown_agents::stand_in::ListedAgents::default()),
        },
    )
    .with_passive_read(
        phone.receivers.clone(),
        repository,
        Arc::new(EveryConversationGranted),
        conversation_test_support::access_policy(),
    )
    .with_issues(issues.clone());
    let session = &phone.session;
    assert!(crate::product::owner_phone::current(&state, session)
        .await
        .unwrap()
        .is_some());

    let created = request(
        &state,
        session,
        "issues.create",
        json!({"requestId": "answer", "projectId": "default", "title": "Answer from the phone"}),
    )
    .await
    .unwrap();
    let id = created["issue"]["issueId"].as_str().unwrap().to_owned();
    let board = Owner::person(
        phone.purpose.organization().clone(),
        phone.purpose.owner().clone(),
    );
    let stored = issues
        .issue(board.clone(), IssueRef::Id(IssueId::new(&id).unwrap()))
        .await
        .unwrap();
    assert_eq!(stored.title.as_str(), "Answer from the phone");

    let read = request(&state, session, "issues.get", json!({"issueId": id}))
        .await
        .unwrap();
    let version = read["issue"]["revision"].as_u64().unwrap();
    let updated = request(
        &state,
        session,
        "issues.update",
        json!({"issueId": id, "ifRevision": version, "title": "Answered from the phone"}),
    )
    .await
    .unwrap();
    let version = updated["issue"]["revision"].as_u64().unwrap();
    let parked = request(
        &state,
        session,
        "issues.setStatus",
        json!({"issueId": id, "ifRevision": version, "action": "park"}),
    )
    .await
    .unwrap();
    let version = parked["issue"]["revision"].as_u64().unwrap();
    request(
        &state,
        session,
        "issues.addComment",
        json!({"requestId": "look", "issueId": id, "body": "Looked at it on the train"}),
    )
    .await
    .unwrap();
    assert_eq!(
        request(
            &state,
            session,
            "issues.setLead",
            json!({"issueId": id, "ifRevision": version, "sessionId": null}),
        )
        .await,
        Err("not_linked".to_owned())
    );
    let stored = issues
        .issue(board.clone(), IssueRef::Id(IssueId::new(&id).unwrap()))
        .await
        .unwrap();
    assert_eq!(stored.title.as_str(), "Answered from the phone");
    assert_eq!(stored.status, Status::Backlog);

    assert_eq!(
        request(
            &state,
            session,
            "issues.create",
            json!({
                "owner": {"kind": "person", "id": "someone-else"},
                "requestId": "theirs",
                "projectId": "default",
                "title": "Not the owner's board",
            }),
        )
        .await,
        Err("not_allowed".to_owned())
    );

    for method in ["issues.follow", "issues.listChildren"] {
        assert!(
            crate::product::socket::admit_now(&state, session, method)
                .await
                .is_ok(),
            "{method}"
        );
    }
    for (method, params) in [
        (
            "issues.setSource",
            json!({"projectId": "default", "source": {"kind": "nessa"}}),
        ),
        ("issues.syncSource", json!({"projectId": "default"})),
        (
            "issues.setHelper",
            json!({"issueId": id, "ifRevision": version, "sessionId": "t", "helping": true}),
        ),
        ("issues.list", json!({})),
        (
            "issues.setExternalLink",
            json!({"issueId": id, "ifRevision": version}),
        ),
        ("issues.getSource", json!({"projectId": "default"})),
        ("issues.getText", json!({"issueId": id})),
    ] {
        assert_eq!(
            request(&state, session, method, params).await,
            Err("not_allowed".to_owned()),
            "{method}"
        );
    }
    assert_eq!(
        crate::product::socket::admit_now(&state, session, "issues.getGithub")
            .await
            .err(),
        Some("not_allowed")
    );
}

async fn stored(issues: &IssuesService, board: &Owner, id: &str) -> nessa_issues::domain::Issue {
    issues
        .issue(board.clone(), IssueRef::Id(IssueId::new(id).unwrap()))
        .await
        .unwrap()
}

fn lead_of(issue: &nessa_issues::domain::Issue) -> Option<String> {
    issue
        .lead
        .as_ref()
        .map(|lead| lead.thread.as_str().to_owned())
}

#[tokio::test]
async fn a_lead_thread_the_phone_starts_or_names_keeps_its_creation_and_viewer_checks() {
    use crate::conversation::application::{ConversationCaller, RequestedConversation};
    use crate::conversation::domain::{
        ChannelDefaults, ChannelName, ChannelNotes, ChannelRequest, ChannelResources,
    };
    use nessa_agent_domain::agent_execution::executions::Initiation;
    use nessa_artifacts::application::ChatArtifacts;
    use nessa_session_view::domain::ConversationApprovalMode::Auto;
    use nessa_session_view::domain::ConversationId;

    let phone = fixture().await;
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let issues = Arc::new(IssuesService::new(
        Arc::new(LocalIssueStore::open(&private.join("issues.sqlite3")).unwrap()),
        Arc::new(CedarIssuePolicyEvaluator::new().unwrap()),
        Arc::new(SystemWallClock),
    ));
    let root = directory.path().join("gateway");
    nessa_local_storage::create_directory(&root).unwrap();
    let (service, provider, repository, _) = conversation_test_support::fixture_with_wiring(
        ConversationLimits::default(),
        crate::conversation::application::ConversationWiring {
            commands: Some(super::channel::command_store()),
            channels: Some(crate::conversation::application::ChannelsWiring {
                store: Arc::new(
                    nessa_conversation_stores::infrastructure::LocalChannelStore::open(
                        &root.join("channels.sqlite3"),
                    )
                    .unwrap(),
                ),
                folders: Arc::new(super::channel::AnyFolder),
            }),
            chat_parts: Some(crate::conversation::application::ChatPartsWiring::disabled()),
            ..Default::default()
        },
    );
    let service = Arc::new(service);
    let context = phone.session.context();
    let desktop = ConversationCaller {
        organization_id: context.organization_id().clone(),
        principal_id: context.principal_id().clone(),
        surface_id: "desktop".into(),
        action_id: "make".into(),
        person: None,
    };
    let auto = service
        .create_channel(
            desktop.clone(),
            desktop.owner(),
            "auto".into(),
            ChannelRequest {
                name: ChannelName::new("auto-project").unwrap(),
                folder: None,
                defaults: ChannelDefaults {
                    agent: nessa_types::agents::AgentId::CLAUDE,
                    model: nessa_session_view::domain::ConversationModelId::new("test").unwrap(),
                    mode: Auto,
                },
                notes: ChannelNotes::new("").unwrap(),
                resources: ChannelResources::new(vec![]).unwrap(),
                coordinator_on: true,
                twin_of: None,
                made_for: None,
            },
        )
        .await
        .unwrap();
    let theirs_id = "00000000-0000-4000-8000-0000000000b2";
    let theirs = ConversationId::new(theirs_id).unwrap();
    service
        .create_command(
            service.commands().unwrap(),
            theirs,
            ConversationCaller {
                principal_id: nessa_auth::domain::PrincipalId::new("someone-else").unwrap(),
                action_id: "theirs".into(),
                ..desktop.clone()
            },
            RequestedConversation {
                agent: None,
                model: None,
                approval_mode: None,
                environment: None,
                channel: None,
                begun_by: None,
                fork: false,
                effort: None,
            },
        )
        .await
        .unwrap();
    let clock = Arc::new(FixedClock);
    let state = ProductRouteState::new(
        ResourceId::new("gateway").unwrap(),
        OrganizationId::new("org").unwrap(),
        AudienceId::new("gateway").unwrap(),
        ProductDependencies {
            verifier: phone.registry.clone(),
            access: phone.registry.clone(),
            clock: clock.clone(),
            policy: Arc::new(CedarPolicyEvaluator::new().unwrap()),
            owner_phone_purpose: phone.devices.clone(),
            owner_phone_policy: Arc::new(
                nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator::new()
                    .unwrap(),
            ),
            owner_phone_receivers: Some(Arc::new(ActualHolding(phone.receivers.clone()))),
            uptime_clock: clock,
            agents: Arc::new(crate::product::shown_agents::stand_in::ListedAgents::default()),
        },
    )
    .with_conversations(service.clone())
    .with_passive_read(
        phone.receivers.clone(),
        repository,
        Arc::new(EveryConversationGranted),
        conversation_test_support::access_policy(),
    )
    .with_issues(issues.clone());
    let session = &phone.session;
    let board = Owner::person(
        phone.purpose.organization().clone(),
        phone.purpose.owner().clone(),
    );
    let mine = "00000000-0000-4000-8000-0000000000b1";
    let made = match crate::product::chat_access::tests::dispatch(
        &state,
        session,
        RequestFrame::new(
            "mine",
            "sessions.create",
            &json!({"sessionId": mine, "requestId": "mine"}),
        )
        .unwrap(),
        Initiation::owner(),
    )
    .await
    {
        OutgoingMessage::Response(frame) => frame,
        OutgoingMessage::Event(frame) => panic!("unexpected event {}", frame.event),
    };
    assert!(made.ok, "{made:?}");

    let named = |lead: &str| json!({"requestId": "named", "projectId": "default", "title": "Named lead", "leadSessionId": lead});
    assert_eq!(
        request(&state, session, "issues.create", named(theirs_id)).await,
        Err("session_not_found".to_owned())
    );
    let created = request(&state, session, "issues.create", named(mine))
        .await
        .unwrap();
    let id = created["issue"]["issueId"].as_str().unwrap().to_owned();
    assert_eq!(
        lead_of(&stored(&issues, &board, &id).await).as_deref(),
        Some(mine)
    );

    let version = stored(&issues, &board, &id).await.version;
    assert_eq!(
        request(
            &state,
            session,
            "issues.setLead",
            json!({"issueId": id, "ifRevision": version, "sessionId": theirs_id}),
        )
        .await,
        Err("session_not_found".to_owned())
    );
    request(
        &state,
        session,
        "issues.setLead",
        json!({"issueId": id, "ifRevision": version, "sessionId": null}),
    )
    .await
    .unwrap();
    let released = stored(&issues, &board, &id).await;
    assert_eq!(lead_of(&released), None);
    request(
        &state,
        session,
        "issues.setLead",
        json!({"issueId": id, "ifRevision": released.version, "sessionId": mine}),
    )
    .await
    .unwrap();
    assert_eq!(
        lead_of(&stored(&issues, &board, &id).await).as_deref(),
        Some(mine)
    );

    let start = |project: &str| json!({"requestId": "started", "projectId": project, "title": "Started from the phone", "startLead": {}});
    assert_eq!(
        request(&state, session, "issues.create", start(auto.id().as_str())).await,
        Err("not_allowed".to_owned())
    );
    let started = request(&state, session, "issues.create", start("default"))
        .await
        .unwrap();
    let started = stored(
        &issues,
        &board,
        started["issue"]["issueId"].as_str().unwrap(),
    )
    .await;
    let lead = lead_of(&started).expect("a lead chat was started");
    let again = request(&state, session, "issues.create", start("default"))
        .await
        .unwrap();
    assert_eq!(again["issue"]["issueId"], started.id.as_str());
    assert_eq!(again["issue"]["lead"]["sessionId"], lead);

    let lost = |name: &str| {
        let store = LocalIssueStore::open(&private.join(name)).unwrap();
        let issues = IssuesService::new(
            Arc::new(store),
            Arc::new(CedarIssuePolicyEvaluator::new().unwrap()),
            Arc::new(SystemWallClock),
        );
        state.clone().with_issues(Arc::new(issues))
    };
    let saved_later = request(&lost("lost"), session, "issues.create", start("default"))
        .await
        .unwrap();
    assert_eq!(saved_later["issue"]["issueId"], started.id.as_str());
    assert_eq!(saved_later["issue"]["lead"]["sessionId"], lead);
    let gone = ConversationCaller {
        action_id: "gone".into(),
        ..desktop.clone()
    };
    service
        .delete_with(
            ConversationId::new(&lead).unwrap(),
            gone,
            ChatArtifacts::Delete,
        )
        .await
        .unwrap();
    assert_eq!(
        request(&lost("gone"), session, "issues.create", start("default")).await,
        Err("session_not_started".to_owned())
    );

    let mut other = start("default");
    other["startLead"] = json!({ "model": "another" });
    other["requestId"] = json!("broke");
    let mut broke = start("default");
    broke["requestId"] = json!("broke");
    *provider.open_failure.lock().unwrap() =
        Some(nessa_agent_ports::agent_execution::agents::AgentError::Closed);
    let first = request(&state, session, "issues.create", broke.clone()).await;
    assert!(first.is_err(), "{first:?}");
    let reused = request(&state, session, "issues.create", other).await;
    assert_eq!(reused, Err("request_reused".to_owned()));
    for _ in 0..2 {
        let broken = request(&state, session, "issues.create", broke.clone()).await;
        assert_eq!(broken, Err("session_not_started".to_owned()));
    }

    let mut both = start("default");
    both["requestId"] = json!("both");
    let (one, other) = tokio::join!(
        request(&state, session, "issues.create", both.clone()),
        request(&state, session, "issues.create", both),
    );
    let (one, other) = (one.unwrap(), other.unwrap());
    assert_eq!(one["issue"]["issueId"], other["issue"]["issueId"]);
    let id = one["issue"]["issueId"].as_str().unwrap();
    let lead = lead_of(&stored(&issues, &board, id).await).expect("one lead chat");
    assert_eq!(other["issue"]["lead"]["sessionId"], lead);
    let lead = ConversationId::new(&lead).unwrap();
    service.admits_viewer(&lead, &desktop).await.unwrap();

    let in_auto = request(
        &state,
        session,
        "issues.create",
        json!({"requestId": "later", "projectId": auto.id().as_str(), "title": "Hand it on later"}),
    )
    .await
    .unwrap();
    let in_auto = stored(
        &issues,
        &board,
        in_auto["issue"]["issueId"].as_str().unwrap(),
    )
    .await;
    assert_eq!(
        request(
            &state,
            session,
            "issues.setLead",
            json!({"issueId": in_auto.id.as_str(), "ifRevision": in_auto.version, "startLead": {}}),
        )
        .await,
        Err("not_allowed".to_owned())
    );
    let fresh = request(
        &state,
        session,
        "issues.create",
        json!({"requestId": "fresh", "projectId": "default", "title": "Hand it a new thread"}),
    )
    .await
    .unwrap();
    let fresh = stored(&issues, &board, fresh["issue"]["issueId"].as_str().unwrap()).await;
    request(
        &state,
        session,
        "issues.setLead",
        json!({"issueId": fresh.id.as_str(), "ifRevision": fresh.version, "startLead": {}}),
    )
    .await
    .unwrap();
    assert!(lead_of(&stored(&issues, &board, fresh.id.as_str()).await).is_some());
}
