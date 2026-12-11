use super::{fixture, ActualHolding};
use crate::agents_test_support::StubAgentProbe;
use crate::conversation::application::ConversationLimits;
use crate::conversation_test_support::{self, EveryConversationGranted};
use crate::product::{ProductDependencies, ProductRouteState};
use nessa_auth::adapters::cedar::CedarPolicyEvaluator;
use nessa_auth::application::ports::Clock;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::{AudienceId, OrganizationId, Owner, ResourceId};
use nessa_issues::application::{IssueRef, IssuesService};
use nessa_issues::domain::{IssueId, Status};
use nessa_issues::infrastructure::{
    cedar::CedarIssuePolicyEvaluator, LocalIssueStore, SystemWallClock,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use serde_json::{json, Value};
use std::sync::Arc;

struct FixedClock;
impl Clock for FixedClock {
    fn unix_milliseconds(&self) -> u64 {
        110_001
    }
}
impl nessa_protocol::clock::Clock for FixedClock {
    fn elapsed_ms(&self) -> u64 {
        1
    }
}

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
    match crate::product::issues::dispatch(state, session, frame).await {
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
            owner_phone_purpose: phone.registry.clone(),
            owner_phone_policy: Arc::new(
                crate::conversation::infrastructure::CedarOwnerPhonePolicyEvaluator::new().unwrap(),
            ),
            owner_phone_receivers: Some(Arc::new(ActualHolding(phone.receivers.clone()))),
            uptime_clock: clock,
            agent_probe: Arc::new(StubAgentProbe::answering(false, false)),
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
        "issue.create",
        json!({"projectId": "default", "title": "Answer from the phone"}),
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

    let read = request(&state, session, "issue.read", json!({"issue": id}))
        .await
        .unwrap();
    let version = read["issue"]["version"].as_u64().unwrap();
    let updated = request(
        &state,
        session,
        "issue.update",
        json!({"issue": id, "version": version, "title": "Answered from the phone"}),
    )
    .await
    .unwrap();
    let version = updated["issue"]["version"].as_u64().unwrap();
    let parked = request(
        &state,
        session,
        "issue.setStatus",
        json!({"issue": id, "version": version, "action": "park"}),
    )
    .await
    .unwrap();
    let version = parked["issue"]["version"].as_u64().unwrap();
    request(
        &state,
        session,
        "issue.comment",
        json!({"issue": id, "body": "Looked at it on the train"}),
    )
    .await
    .unwrap();
    assert_eq!(
        request(
            &state,
            session,
            "issue.handOff",
            json!({"issue": id, "version": version, "threadId": null}),
        )
        .await,
        Err("issue_not_there".to_owned())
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
            "issue.create",
            json!({
                "owner": {"kind": "person", "id": "someone-else"},
                "projectId": "default",
                "title": "Not the owner's board",
            }),
        )
        .await,
        Err("issue_not_permitted".to_owned())
    );

    for method in ["issue.subscribe", "issue.unsubscribe", "issue.page"] {
        assert!(
            crate::product::socket::admit_now(&state, session, method)
                .await
                .is_ok(),
            "{method}"
        );
    }
    for (method, params) in [
        (
            "issue.setSource",
            json!({"projectId": "default", "source": {"kind": "nessa"}}),
        ),
        ("issue.sync", json!({"projectId": "default"})),
        (
            "issue.setHelper",
            json!({"issue": id, "version": version, "threadId": "t", "helping": true}),
        ),
        ("issue.list", json!({})),
    ] {
        assert_eq!(
            request(&state, session, method, params).await,
            Err("forbidden".to_owned()),
            "{method}"
        );
    }
    assert_eq!(
        crate::product::socket::admit_now(&state, session, "issue.readGithub")
            .await
            .err(),
        Some("forbidden")
    );
}

#[tokio::test]
async fn a_lead_thread_the_phone_starts_or_names_keeps_its_creation_and_viewer_checks() {
    use crate::conversation::domain::{
        ChannelDefaults, ChannelName, ChannelNotes, ChannelRequest, ChannelResources,
    };
    use nessa_protocol::conversation::domain::ConversationApprovalMode::{Ask, Auto};

    let phone = fixture().await;
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let issues = Arc::new(IssuesService::new(
        Arc::new(LocalIssueStore::open(&private.join("issues.sqlite3")).unwrap()),
        Arc::new(CedarIssuePolicyEvaluator::new().unwrap()),
        Arc::new(SystemWallClock),
    ));
    let (service, _, repository, _) =
        conversation_test_support::fixture(ConversationLimits::default());
    super::channel::bind_command_store(&service);
    let root = directory.path().join("gateway");
    nessa_local_storage::create_directory(&root).unwrap();
    service.bind_channels(
        Arc::new(
            crate::conversation::infrastructure::LocalChannelStore::open(
                &root.join("channels.sqlite3"),
            )
            .unwrap(),
        ),
        Arc::new(super::channel::AnyFolder),
    );
    let context = phone.session.context();
    let owner = crate::conversation::application::ConversationCaller {
        organization_id: context.organization_id().clone(),
        principal_id: context.principal_id().clone(),
        surface_id: "desktop".into(),
        action_id: "make".into(),
        person: None,
    };
    let channel = |name: &str, mode| ChannelRequest {
        name: ChannelName::new(name).unwrap(),
        folder: None,
        defaults: ChannelDefaults {
            agent: nessa_protocol::agents::AgentId::CLAUDE,
            model: nessa_protocol::conversation::domain::ConversationModelId::new("test").unwrap(),
            mode,
        },
        notes: ChannelNotes::new("").unwrap(),
        resources: ChannelResources::new(vec![]).unwrap(),
        coordinator_on: true,
        twin_of: None,
    };
    let auto = service
        .create_channel(
            owner.clone(),
            owner.owner(),
            "auto".into(),
            channel("auto-project", Auto),
        )
        .await
        .unwrap();
    let ask = service
        .create_channel(
            owner.clone(),
            owner.owner(),
            "ask".into(),
            channel("ask-project", Ask),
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
            owner_phone_purpose: phone.registry.clone(),
            owner_phone_policy: Arc::new(
                crate::conversation::infrastructure::CedarOwnerPhonePolicyEvaluator::new().unwrap(),
            ),
            owner_phone_receivers: Some(Arc::new(ActualHolding(phone.receivers.clone()))),
            uptime_clock: clock,
            agent_probe: Arc::new(StubAgentProbe::answering(false, false)),
        },
    )
    .with_conversations(Arc::new(service))
    .with_passive_read(
        phone.receivers.clone(),
        repository,
        Arc::new(EveryConversationGranted),
        conversation_test_support::access_policy(),
    )
    .with_issues(issues);
    let session = &phone.session;
    let start = |project: &str| json!({"projectId": project, "title": "Start it from the phone", "startLead": {}});

    assert_eq!(
        request(&state, session, "issue.create", start(auto.id().as_str())).await,
        Err("issue_not_permitted".to_owned())
    );
    let in_ask = request(&state, session, "issue.create", start(ask.id().as_str())).await;
    assert_ne!(in_ask, Err("issue_not_permitted".to_owned()));
    assert_ne!(in_ask, Err("forbidden".to_owned()));
    assert_eq!(
        request(
            &state,
            session,
            "issue.create",
            json!({
                "projectId": "default",
                "title": "Named lead",
                "leadThreadId": "00000000-0000-4000-8000-0000000000aa",
            }),
        )
        .await,
        Err("issue_thread_not_found".to_owned())
    );
}
