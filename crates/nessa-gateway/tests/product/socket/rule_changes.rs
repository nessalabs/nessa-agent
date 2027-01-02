use super::*;

use crate::conversation::application::{
    ChannelFolders, ChannelsWiring, ConversationCaller, ConversationDependencies,
    ConversationLimits, ConversationService, ConversationWiring, FolderRefusal, RuleChangeOp,
    RuleChangeRequest,
};
use crate::conversation::domain::{
    ChannelDefaults, ChannelId, ChannelName, ChannelNotes, ChannelPath, ChannelRequest,
    ChannelResources,
};
use crate::product::ProductDependencies;
use nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock;
use nessa_conversation_stores::infrastructure::{
    CedarOwnerPhonePolicyEvaluator, LocalChannelStore,
};
use nessa_conversation_stores::owner_phone_test_support::{self, ActualHolding};
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_types::agents::AgentId;

struct AllowAnyFolder;

impl ChannelFolders for AllowAnyFolder {
    fn make(&self, id: &ChannelId) -> Result<ChannelPath, FolderRefusal> {
        Ok(ChannelPath::new(format!("/tmp/{}", id.as_str()).into()).unwrap())
    }

    fn let_go(&self, _: &ChannelId) -> Result<(), FolderRefusal> {
        Ok(())
    }

    fn accept_folder(&self, chosen: &ChannelPath) -> Result<ChannelPath, FolderRefusal> {
        Ok(chosen.clone())
    }

    fn accept_resource(&self, path: &ChannelPath) -> Result<ChannelPath, FolderRefusal> {
        Ok(path.clone())
    }
}

struct FailingReceiverBinding(ReadRefusal);

impl ReceiverAuthority for FailingReceiverBinding {
    fn resolve<'a>(
        &'a self,
        _: &'a CredentialId,
    ) -> Pin<Box<dyn Future<Output = Result<Option<ReceiverBinding>, ReadRefusal>> + Send + 'a>>
    {
        let refusal = self.0;
        Box::pin(async move { Err(refusal) })
    }
}

struct GateUnpairedBinding {
    delay_on_call: usize,
    calls: std::sync::atomic::AtomicUsize,
    entered: Arc<tokio::sync::Notify>,
    release: Arc<tokio::sync::Notify>,
}

impl ReceiverAuthority for GateUnpairedBinding {
    fn resolve<'a>(
        &'a self,
        _: &'a CredentialId,
    ) -> Pin<Box<dyn Future<Output = Result<Option<ReceiverBinding>, ReadRefusal>> + Send + 'a>>
    {
        let call = self.calls.fetch_add(1, Ordering::SeqCst) + 1;
        let should_delay = call == self.delay_on_call;
        let entered = Arc::clone(&self.entered);
        let release = Arc::clone(&self.release);
        Box::pin(async move {
            if should_delay {
                entered.notify_one();
                release.notified().await;
            }
            Ok(None)
        })
    }
}

fn rule_change_authorized_fixture() -> (ProductRouteState, Arc<Authority>) {
    let (state, authority) = fixture(MembershipRole::Member);
    *authority.snapshot.lock().unwrap() = snapshot_with(
        MembershipRole::Member,
        MembershipStatus::Active,
        &nessa_types::permissions::work_and(&["machines.read", "agents.read"]),
    );
    (state, authority)
}

fn send_follow_rules(peer: &mut TestPeer, id: &str, follow_id: &str) {
    peer.input
        .send(Ok(Message::Text(
            json!({
                "type": "req",
                "id": id,
                "method": "projects.followRules",
                "params": { "followId": follow_id }
            })
            .to_string()
            .into(),
        )))
        .unwrap();
}

async fn next_event(peer: &mut TestPeer) -> Value {
    let Message::Text(frame) = timeout(Duration::from_secs(2), peer.message())
        .await
        .expect("event arrives")
    else {
        panic!("text frame expected");
    };
    serde_json::from_str(&frame).unwrap()
}

fn caller_for(org: &str, principal: &str) -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new(org).unwrap(),
        principal_id: PrincipalId::new(principal).unwrap(),
        surface_id: "credential".to_owned(),
        action_id: "confirm-rule".to_owned(),
        person: None,
    }
}

async fn confirm_rule_for(
    service: &ConversationService,
    org: &str,
    principal: &str,
    project_id: &str,
    text: &str,
) -> String {
    let outcome = service
        .change_rule(
            caller_for(org, principal),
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
        .expect("rule confirmed");
    outcome.rule.expect("confirmed rule returned").id
}

async fn confirm_default_rule(service: &ConversationService, text: &str) {
    let _ = confirm_rule_for(
        service,
        "organization",
        "principal",
        ChannelId::DEFAULT,
        text,
    )
    .await;
}

pub(super) fn stored_conversations() -> (tempfile::TempDir, Arc<ConversationService>) {
    let dir = tempfile::tempdir().unwrap();
    let private = dir.path().join("conversations");
    nessa_local_storage::create_directory(&private).unwrap();
    let policy = conversation_support::access_policy();
    let store = Arc::new(
        LocalConversationStore::open(&private.join("metadata.sqlite3"))
            .unwrap()
            .with_access_policy(Arc::clone(&policy)),
    );
    let provider = Arc::new(conversation_support::ProviderFactory::default());
    let service = Arc::new(
        ConversationService::with_wiring(
            ConversationDependencies {
                input_files: None,
                access_policy: policy,
                agents: conversation_support::only(Arc::new(conversation_support::Provider::new(
                    provider,
                ))),
                storage: Arc::new(conversation_support::InMemoryStorage::new()),
                metadata: store.clone(),
                mode_audit: Arc::new(conversation_support::AcceptingModeAudit),
                creation_audit: Arc::new(conversation_support::AcceptingCreationAudit),
                file_link_audit: Arc::new(conversation_support::RecordingFileLinkAudit::default()),
                turn_origin_audit: Arc::new(
                    conversation_support::RecordingTurnOriginAudit::default(),
                ),
                attachments: None,
                summaries: store.clone(),
                listing: store,
                deletion_audit: Arc::new(conversation_support::AcceptingDeletionAudit),
                provider_sessions: conversation_support::claude_erasers(),
                deletion_budgets: conversation_support::DELETION_BUDGETS,
                message_commit_clock: Arc::new(RuntimeMessageCommitClock::new()),
                clock: Arc::new(conversation_support::TestClock),
                environment: conversation_support::in_process_environment(),
            },
            ConversationLimits::default(),
            None,
            ConversationWiring {
                channels: Some(ChannelsWiring {
                    store: Arc::new(
                        LocalChannelStore::open(&private.join("channels.sqlite3")).unwrap(),
                    ),
                    folders: Arc::new(AllowAnyFolder),
                }),
                ..Default::default()
            },
        )
        .unwrap(),
    );
    (dir, service)
}

#[tokio::test]
async fn follow_rules_delivers_initial_picture_and_advances_on_admitted_rule_change() {
    let (_dir, service) = stored_conversations();
    let (state, _) = rule_change_authorized_fixture();
    let state = state.with_conversations(Arc::clone(&service));
    let session = authenticate(&state).await;
    let (socket, mut peer) = test_socket(None);
    let task = tokio::spawn(run_authenticated(socket, state, session));

    send_follow_rules(&mut peer, "open-1", "rules-1");
    let answer = timeout(Duration::from_secs(2), peer.message())
        .await
        .expect("open answer arrives");
    assert_success(answer, "open-1");

    let initial = next_event(&mut peer).await;
    assert_eq!(initial["event"], "follows.changed");
    assert_eq!(initial["payload"]["followId"], "rules-1");
    assert_eq!(initial["payload"]["whole"], true);
    assert_eq!(initial["payload"]["change"]["revision"], 0);

    confirm_default_rule(&service, "Always keep ledger order").await;

    let updated = next_event(&mut peer).await;
    assert_eq!(updated["event"], "follows.changed");
    assert_eq!(updated["payload"]["followId"], "rules-1");
    assert_eq!(updated["payload"]["whole"], true);
    assert_eq!(updated["payload"]["change"]["revision"], 1);

    drop(peer);
    timeout(Duration::from_secs(2), task)
        .await
        .expect("socket exits cleanly")
        .unwrap();
}

#[tokio::test]
async fn follow_rules_ignores_cross_org_other_principal_and_unadmitted_channel_notices() {
    let (_dir, service) = stored_conversations();
    let (state, _) = rule_change_authorized_fixture();
    let state = state.with_conversations(Arc::clone(&service));
    let session = authenticate(&state).await;
    let (socket, mut peer) = test_socket(None);
    let task = tokio::spawn(run_authenticated(socket, state, session));

    send_follow_rules(&mut peer, "open-iso", "rules-iso");
    let answer = timeout(Duration::from_secs(2), peer.message())
        .await
        .expect("open answer arrives");
    assert_success(answer, "open-iso");

    let initial = next_event(&mut peer).await;
    assert_eq!(initial["event"], "follows.changed");
    assert_eq!(initial["payload"]["change"]["revision"], 0);

    let _ = confirm_rule_for(
        &service,
        "organization",
        "other-principal",
        ChannelId::DEFAULT,
        "Other principal default rule",
    )
    .await;
    let _ = confirm_rule_for(
        &service,
        "organization",
        "other-principal",
        "all",
        "Other principal all-projects rule",
    )
    .await;
    let _ = confirm_rule_for(
        &service,
        "other-org",
        "principal",
        ChannelId::DEFAULT,
        "Other org rule",
    )
    .await;

    let other_caller = caller_for("organization", "other-principal");
    let private_channel = service
        .create_channel(
            other_caller.clone(),
            other_caller.owner(),
            "private-chan-req".to_owned(),
            ChannelRequest {
                name: ChannelName::new("private-chan").unwrap(),
                folder: None,
                defaults: ChannelDefaults {
                    agent: AgentId::CLAUDE,
                    model: ConversationModelId::new("test").unwrap(),
                    mode: ConversationApprovalMode::Auto,
                },
                notes: ChannelNotes::new("").unwrap(),
                resources: ChannelResources::new(vec![]).unwrap(),
                coordinator_on: true,
                twin_of: None,
                made_for: None,
            },
        )
        .await
        .expect("other principal private channel created");
    let _ = confirm_rule_for(
        &service,
        "organization",
        "other-principal",
        private_channel.id().as_str(),
        "Other principal private channel rule",
    )
    .await;

    assert!(
        timeout(Duration::from_millis(150), peer.message())
            .await
            .is_err(),
        "unauthorized rule changes must not emit a follow frame"
    );

    confirm_default_rule(&service, "Admitted rule").await;

    let updated = next_event(&mut peer).await;
    assert_eq!(updated["event"], "follows.changed");
    assert_eq!(updated["payload"]["followId"], "rules-iso");
    assert_eq!(updated["payload"]["change"]["revision"], 1);

    drop(peer);
    timeout(Duration::from_secs(2), task)
        .await
        .expect("socket exits cleanly")
        .unwrap();
}

#[tokio::test]
async fn follow_rules_advances_once_on_broadcast_lag_and_stops_on_revocation() {
    let (_dir, service) = stored_conversations();
    let entered = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    let (state, authority) = rule_change_authorized_fixture();
    let state = state
        .with_conversations(Arc::clone(&service))
        .with_passive_read(
            Arc::new(GateUnpairedBinding {
                delay_on_call: 1,
                calls: std::sync::atomic::AtomicUsize::new(0),
                entered: Arc::clone(&entered),
                release: Arc::clone(&release),
            }),
            repository_of(vec![]),
            Arc::new(GrantedConversation(String::new())),
            conversation_support::access_policy(),
        );
    let session = authenticate(&state).await;
    let (socket, mut peer) = test_socket(None);
    let task = tokio::spawn(run_authenticated(socket, state, session));

    send_follow_rules(&mut peer, "open-lag", "rules-lag");
    let answer = timeout(Duration::from_secs(2), peer.message())
        .await
        .expect("open answer arrives");
    assert_success(answer, "open-lag");

    timeout(Duration::from_secs(2), entered.notified())
        .await
        .expect("admit_rules enters delayed binding");

    for i in 0..70u64 {
        let _ = confirm_rule_for(
            &service,
            &format!("other-org-{i}"),
            "principal",
            ChannelId::DEFAULT,
            "Lag seed",
        )
        .await;
    }
    release.notify_one();

    let lagged = next_event(&mut peer).await;
    assert_eq!(lagged["event"], "follows.changed");
    assert_eq!(lagged["payload"]["followId"], "rules-lag");
    assert_eq!(lagged["payload"]["change"]["revision"], 1);

    revoke(&authority);
    for i in 70..140u64 {
        let _ = confirm_rule_for(
            &service,
            &format!("other-org-{i}"),
            "principal",
            ChannelId::DEFAULT,
            "Lag after revoke",
        )
        .await;
    }

    let ended = next_event(&mut peer).await;
    assert_eq!(ended["event"], "follows.ended");
    assert_eq!(ended["payload"]["followId"], "rules-lag");
    assert_eq!(ended["payload"]["again"], false);

    drop(peer);
    timeout(Duration::from_secs(2), task)
        .await
        .expect("socket exits cleanly")
        .unwrap();
}

#[tokio::test]
async fn follow_rules_refuses_paired_binding() {
    let (_dir, service) = stored_conversations();
    let (state, _) = rule_change_authorized_fixture();
    let state = state
        .with_conversations(Arc::clone(&service))
        .with_passive_read(
            Arc::new(DeviceBinding),
            repository_of(vec![]),
            Arc::new(GrantedConversation(String::new())),
            conversation_support::access_policy(),
        );
    let session = authenticate(&state).await;
    let (socket, mut peer) = test_socket(None);
    let task = tokio::spawn(run_authenticated(socket, state, session));

    send_follow_rules(&mut peer, "open-paired", "rules-paired");
    let answer = timeout(Duration::from_secs(2), peer.message())
        .await
        .expect("open answer arrives");
    assert_success(answer, "open-paired");

    let ended = next_event(&mut peer).await;
    assert_eq!(ended["event"], "follows.ended");
    assert_eq!(ended["payload"]["followId"], "rules-paired");
    assert_eq!(ended["payload"]["again"], false);
    assert_eq!(ended["payload"]["refusal"]["code"], "not_allowed");

    drop(peer);
    timeout(Duration::from_secs(2), task)
        .await
        .expect("socket exits cleanly")
        .unwrap();
}

#[tokio::test]
async fn follow_rules_handles_paired_binding_error() {
    for (refusal, expected_again, expected_code) in [
        (ReadRefusal::Unauthorized, false, Some("not_signed_in")),
        (ReadRefusal::Unverifiable, true, Some("busy")),
    ] {
        let (_dir, service) = stored_conversations();
        let (state, _) = rule_change_authorized_fixture();
        let state = state
            .with_conversations(Arc::clone(&service))
            .with_passive_read(
                Arc::new(FailingReceiverBinding(refusal)),
                repository_of(vec![]),
                Arc::new(GrantedConversation(String::new())),
                conversation_support::access_policy(),
            );
        let session = authenticate(&state).await;
        let (socket, mut peer) = test_socket(None);
        let task = tokio::spawn(run_authenticated(socket, state, session));

        send_follow_rules(&mut peer, "open-err", "rules-err");
        let answer = timeout(Duration::from_secs(2), peer.message())
            .await
            .expect("open answer arrives");
        assert_success(answer, "open-err");

        let ended = next_event(&mut peer).await;
        assert_eq!(ended["event"], "follows.ended");
        assert_eq!(ended["payload"]["followId"], "rules-err");
        assert_eq!(ended["payload"]["again"], expected_again);
        assert_eq!(ended["payload"]["refusal"]["code"].as_str(), expected_code);

        drop(peer);
        timeout(Duration::from_secs(2), task)
            .await
            .expect("socket exits cleanly")
            .unwrap();
    }
}

#[tokio::test]
async fn follow_rules_refuses_credential_without_projects_read() {
    let (_dir, service) = stored_conversations();
    let (state, authority) = fixture(MembershipRole::Member);
    *authority.snapshot.lock().unwrap() = snapshot_with(
        MembershipRole::Member,
        MembershipStatus::Active,
        &["machines.read"],
    );
    let state = state.with_conversations(Arc::clone(&service));
    let session = authenticate(&state).await;
    let (socket, mut peer) = test_socket(None);
    let task = tokio::spawn(run_authenticated(socket, state, session));

    send_follow_rules(&mut peer, "open-denied", "rules-denied");
    let answer = timeout(Duration::from_secs(2), peer.message())
        .await
        .expect("open answer arrives");
    assert_success(answer, "open-denied");

    let ended = next_event(&mut peer).await;
    assert_eq!(ended["event"], "follows.ended");
    assert_eq!(ended["payload"]["followId"], "rules-denied");
    assert_eq!(ended["payload"]["again"], false);
    assert_eq!(ended["payload"]["refusal"]["code"], "not_allowed");

    drop(peer);
    timeout(Duration::from_secs(2), task)
        .await
        .expect("socket exits cleanly")
        .unwrap();
}

#[tokio::test]
async fn follow_rules_stops_after_revocation_deactivation_or_browser_logout() {
    #[derive(Clone, Copy)]
    enum Invalidation {
        RevokeCredential,
        DeactivateMembership,
        LogoutBrowserSession,
    }

    for kind in [
        Invalidation::RevokeCredential,
        Invalidation::DeactivateMembership,
        Invalidation::LogoutBrowserSession,
    ] {
        let (_dir, service) = stored_conversations();
        let (mut state, authority) = rule_change_authorized_fixture();
        state = state.with_conversations(Arc::clone(&service));
        let session = authenticate(&state).await;
        let browser_present = Arc::new(AtomicBool::new(true));
        if matches!(kind, Invalidation::LogoutBrowserSession) {
            let origin = "https://127.0.0.1:1443";
            state.browser.sessions = Some(Arc::new(PresenceStore {
                present: Arc::clone(&browser_present),
                session: BrowserSessionState::new(
                    session.context().credential_id().clone(),
                    BrowserSessionOrigin::new(origin.to_owned()).unwrap(),
                    100,
                )
                .unwrap(),
            }));
            state.browser.session_id = Some("a".repeat(64));
            state.browser.session_origin = Some(origin.to_owned());
        }
        let (socket, mut peer) = test_socket(None);
        let task = tokio::spawn(run_authenticated(socket, state, session));

        send_follow_rules(&mut peer, "open-inv", "rules-inv");
        let answer = timeout(Duration::from_secs(2), peer.message())
            .await
            .expect("open answer arrives");
        assert_success(answer, "open-inv");

        let initial = next_event(&mut peer).await;
        assert_eq!(initial["event"], "follows.changed");
        assert_eq!(initial["payload"]["change"]["revision"], 0);

        match kind {
            Invalidation::RevokeCredential => revoke(&authority),
            Invalidation::DeactivateMembership => {
                *authority.snapshot.lock().unwrap() = snapshot_with(
                    MembershipRole::Member,
                    MembershipStatus::Disabled,
                    &nessa_types::permissions::work_and(&["machines.read", "agents.read"]),
                );
            }
            Invalidation::LogoutBrowserSession => {
                browser_present.store(false, Ordering::SeqCst);
            }
        }

        confirm_default_rule(&service, "Rule after invalidation").await;

        let ended = next_event(&mut peer).await;
        assert_eq!(ended["event"], "follows.ended");
        assert_eq!(ended["payload"]["followId"], "rules-inv");
        assert_eq!(ended["payload"]["again"], false);

        drop(peer);
        timeout(Duration::from_secs(2), task)
            .await
            .expect("socket exits cleanly")
            .unwrap();
    }
}

#[tokio::test]
async fn follow_rules_refuses_owner_phone_without_passive_read() {
    struct FixedPhoneClock;
    impl Clock for FixedPhoneClock {
        fn unix_milliseconds(&self) -> u64 {
            110_001
        }
    }
    impl UptimeClock for FixedPhoneClock {
        fn elapsed_ms(&self) -> u64 {
            1
        }
    }

    let phone = owner_phone_test_support::fixture().await;
    let (_dir, service) = stored_conversations();
    let clock = Arc::new(FixedPhoneClock);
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
            owner_phone_policy: Arc::new(CedarOwnerPhonePolicyEvaluator::new().unwrap()),
            owner_phone_receivers: Some(Arc::new(ActualHolding(phone.receivers.clone()))),
            uptime_clock: clock,
            agents: Arc::new(crate::product::shown_agents::stand_in::ListedAgents::default()),
        },
    )
    .with_conversations(Arc::clone(&service));
    assert!(state.reads.passive_read.is_none());

    let (socket, mut peer) = test_socket(None);
    let task = tokio::spawn(run_authenticated(socket, state, phone.session));

    send_follow_rules(&mut peer, "open-phone", "rules-phone");
    let answer = timeout(Duration::from_secs(2), peer.message())
        .await
        .expect("open answer arrives");
    assert_success(answer, "open-phone");

    let ended = next_event(&mut peer).await;
    assert_eq!(ended["event"], "follows.ended");
    assert_eq!(ended["payload"]["followId"], "rules-phone");
    assert_eq!(ended["payload"]["again"], true);
    assert_eq!(ended["payload"]["refusal"]["code"], "busy");

    drop(peer);
    timeout(Duration::from_secs(2), task)
        .await
        .expect("socket exits cleanly")
        .unwrap();
}

#[tokio::test]
async fn follow_rules_refuses_not_supported_when_conversations_unconfigured() {
    let (state, _) = rule_change_authorized_fixture();
    let session = authenticate(&state).await;
    let (socket, mut peer) = test_socket(None);
    let task = tokio::spawn(run_authenticated(socket, state, session));

    send_follow_rules(&mut peer, "open-none", "rules-none");
    let answer = timeout(Duration::from_secs(2), peer.message())
        .await
        .expect("open answer arrives");
    assert_success(answer, "open-none");

    let ended = next_event(&mut peer).await;
    assert_eq!(ended["event"], "follows.ended");
    assert_eq!(ended["payload"]["followId"], "rules-none");
    assert_eq!(ended["payload"]["again"], false);
    assert_eq!(ended["payload"]["refusal"]["code"], "not_supported");

    drop(peer);
    timeout(Duration::from_secs(2), task)
        .await
        .expect("socket exits cleanly")
        .unwrap();
}
