use super::*;

struct DelayedUnpairedBinding {
    entered: Arc<tokio::sync::Notify>,
    release: Arc<tokio::sync::Notify>,
    delayed: AtomicBool,
}

impl ReceiverAuthority for DelayedUnpairedBinding {
    fn resolve<'a>(
        &'a self,
        _: &'a CredentialId,
    ) -> Pin<Box<dyn Future<Output = Result<Option<ReceiverBinding>, ReadRefusal>> + Send + 'a>>
    {
        let should_delay = !self.delayed.swap(true, Ordering::SeqCst);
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

struct ReadyGateSocket {
    inner: TestSocket,
    flushes: usize,
    ready_gate: Option<oneshot::Receiver<()>>,
    ready_sent: Option<oneshot::Sender<()>>,
}

impl Stream for ReadyGateSocket {
    type Item = Result<Message, Error>;

    fn poll_next(
        mut self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> Poll<Option<Self::Item>> {
        Pin::new(&mut self.inner).poll_next(cx)
    }
}

impl Sink<Message> for ReadyGateSocket {
    type Error = std::io::Error;

    fn poll_ready(
        mut self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> Poll<Result<(), Self::Error>> {
        Pin::new(&mut self.inner).poll_ready(cx)
    }

    fn start_send(mut self: Pin<&mut Self>, item: Message) -> Result<(), Self::Error> {
        Pin::new(&mut self.inner).start_send(item)
    }

    fn poll_flush(
        mut self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> Poll<Result<(), Self::Error>> {
        match Pin::new(&mut self.inner).poll_flush(cx) {
            Poll::Ready(Ok(())) => {
                self.flushes += 1;
                if self.flushes >= 2 {
                    if let Some(sent) = self.ready_sent.take() {
                        let _ = sent.send(());
                    }
                    if let Some(gate) = &mut self.ready_gate {
                        if Future::poll(Pin::new(gate), cx).is_pending() {
                            return Poll::Pending;
                        }
                        self.ready_gate = None;
                    }
                }
                Poll::Ready(Ok(()))
            }
            other => other,
        }
    }

    fn poll_close(
        mut self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> Poll<Result<(), Self::Error>> {
        Pin::new(&mut self.inner).poll_close(cx)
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

fn default_rule_notice(
    session: &AuthenticatedSession,
    rule_id: &str,
    rev: u64,
) -> crate::conversation::application::RuleChangeNotice {
    crate::conversation::application::RuleChangeNotice {
        organization_id: session.context().organization_id().clone(),
        project_id: crate::conversation::domain::ChannelId::DEFAULT.to_owned(),
        owner_principal: Some(session.context().principal_id().clone()),
        rule_id: Some(rule_id.to_owned()),
        rev,
    }
}

#[tokio::test]
async fn forward_rule_changes_delivers_notices_buffered_before_paired_binding_resolves() {
    let (service, _, _, _) = conversation_support::fixture(
        crate::conversation::application::ConversationLimits::default(),
    );
    let service = Arc::new(service);
    let entered = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    let (state, _) = rule_change_authorized_fixture();
    let state = state.with_passive_read(
        Arc::new(DelayedUnpairedBinding {
            entered: Arc::clone(&entered),
            release: Arc::clone(&release),
            delayed: AtomicBool::new(false),
        }),
        repository_of(vec![]),
        Arc::new(GrantedConversation(String::new())),
        conversation_support::access_policy(),
    );
    let session = authenticate(&state).await;
    let (tx, updates) = tokio::sync::broadcast::channel(8);
    let first_notice = default_rule_notice(&session, "rule-pre-spawn", 1);
    let second_notice = default_rule_notice(&session, "rule-during-binding", 2);
    tx.send(first_notice.clone()).unwrap();

    let (send, mut recv) = mpsc::channel(4);
    let task = tokio::spawn(forward_rule_changes(
        Arc::clone(&service),
        updates,
        send,
        Arc::new(Semaphore::new(4)),
        state,
        session,
    ));
    timeout(Duration::from_secs(2), entered.notified())
        .await
        .expect("forward_rule_changes enters paired_binding");
    tx.send(second_notice.clone()).unwrap();
    release.notify_one();

    for expected in [&first_notice, &second_notice] {
        let queued = timeout(Duration::from_secs(2), recv.recv())
            .await
            .expect("buffered rule change arrives")
            .expect("forwarder stays alive while sender is open");
        match queued.message {
            WireResponse::RuleChanged { payload } => {
                assert_eq!(payload.project_id, expected.project_id);
                assert_eq!(payload.rule_id, expected.rule_id);
                assert_eq!(payload.revision, expected.rev);
            }
            _ => panic!("expected RuleChanged"),
        }
    }

    drop(tx);
    timeout(Duration::from_secs(2), task)
        .await
        .expect("forwarder exits when broadcast closes")
        .unwrap();
}

#[tokio::test]
async fn forward_rule_changes_drops_buffered_notices_for_paired_binding() {
    let (service, _, _, _) = conversation_support::fixture(
        crate::conversation::application::ConversationLimits::default(),
    );
    let service = Arc::new(service);
    let (state, _) = rule_change_authorized_fixture();
    let state = state.with_passive_read(
        Arc::new(DeviceBinding),
        repository_of(vec![]),
        Arc::new(GrantedConversation(String::new())),
        conversation_support::access_policy(),
    );
    let session = authenticate(&state).await;
    let (tx, updates) = tokio::sync::broadcast::channel(8);
    tx.send(default_rule_notice(&session, "rule-paired-drop", 1))
        .unwrap();

    let (send, mut recv) = mpsc::channel(4);
    timeout(
        Duration::from_secs(2),
        forward_rule_changes(
            Arc::clone(&service),
            updates,
            send,
            Arc::new(Semaphore::new(4)),
            state,
            session,
        ),
    )
    .await
    .expect("paired binding exits immediately");

    assert_eq!(tx.receiver_count(), 0);
    assert!(timeout(Duration::from_secs(2), recv.recv())
        .await
        .expect("receiver closes")
        .is_none());
}

#[tokio::test]
async fn forward_rule_changes_drops_buffered_notices_on_paired_binding_error() {
    for refusal in [ReadRefusal::Unauthorized, ReadRefusal::Unverifiable] {
        let (service, _, _, _) = conversation_support::fixture(
            crate::conversation::application::ConversationLimits::default(),
        );
        let service = Arc::new(service);
        let (state, _) = rule_change_authorized_fixture();
        let state = state.with_passive_read(
            Arc::new(FailingReceiverBinding(refusal)),
            repository_of(vec![]),
            Arc::new(GrantedConversation(String::new())),
            conversation_support::access_policy(),
        );
        let session = authenticate(&state).await;
        let (tx, updates) = tokio::sync::broadcast::channel(8);
        tx.send(default_rule_notice(&session, "rule-binding-err", 1))
            .unwrap();

        let (send, mut recv) = mpsc::channel(4);
        timeout(
            Duration::from_secs(2),
            forward_rule_changes(
                Arc::clone(&service),
                updates,
                send,
                Arc::new(Semaphore::new(4)),
                state,
                session,
            ),
        )
        .await
        .expect("binding error exits immediately");

        assert_eq!(tx.receiver_count(), 0, "{refusal:?}");
        assert!(
            timeout(Duration::from_secs(2), recv.recv())
                .await
                .expect("receiver closes")
                .is_none(),
            "{refusal:?}"
        );
    }
}

#[tokio::test]
async fn forward_rule_changes_emits_coalesced_refresh_on_lag_for_authorized_session() {
    let (service, _, _, _) = conversation_support::fixture(
        crate::conversation::application::ConversationLimits::default(),
    );
    let service = Arc::new(service);
    let entered = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    let (state, _) = rule_change_authorized_fixture();
    let state = state.with_passive_read(
        Arc::new(DelayedUnpairedBinding {
            entered: Arc::clone(&entered),
            release: Arc::clone(&release),
            delayed: AtomicBool::new(false),
        }),
        repository_of(vec![]),
        Arc::new(GrantedConversation(String::new())),
        conversation_support::access_policy(),
    );
    let session = authenticate(&state).await;
    let (tx, updates) = tokio::sync::broadcast::channel(2);
    let (send, mut recv) = mpsc::channel(4);
    let task = tokio::spawn(forward_rule_changes(
        Arc::clone(&service),
        updates,
        send,
        Arc::new(Semaphore::new(4)),
        state,
        session.clone(),
    ));
    timeout(Duration::from_secs(2), entered.notified())
        .await
        .expect("startup enters paired_binding");

    tx.send(default_rule_notice(&session, "rule-evicted", 1))
        .unwrap();
    let other_org = OrganizationId::new("other-organization").unwrap();
    for rev in 1..=2 {
        tx.send(crate::conversation::application::RuleChangeNotice {
            organization_id: other_org.clone(),
            project_id: "secret-project".to_owned(),
            owner_principal: None,
            rule_id: Some(format!("other-rule-{rev}")),
            rev,
        })
        .unwrap();
    }
    release.notify_one();

    let queued = timeout(Duration::from_secs(2), recv.recv())
        .await
        .expect("coalesced refresh arrives after lag")
        .expect("forwarder emits coalesced refresh");
    match queued.message {
        WireResponse::RuleChanged { payload } => {
            assert_eq!(
                payload.project_id,
                crate::conversation::domain::ChannelId::DEFAULT
            );
            assert_eq!(payload.rule_id, None);
            assert_eq!(payload.revision, 0);
        }
        _ => panic!("expected RuleChanged"),
    }

    drop(tx);
    assert!(timeout(Duration::from_secs(2), recv.recv())
        .await
        .expect("no cross-org frames follow")
        .is_none());
    timeout(Duration::from_secs(2), task)
        .await
        .expect("forwarder exits cleanly")
        .unwrap();
}

#[tokio::test]
async fn forward_rule_changes_drops_updates_on_lag_after_revocation() {
    let (service, _, _, _) = conversation_support::fixture(
        crate::conversation::application::ConversationLimits::default(),
    );
    let service = Arc::new(service);
    let (state, authority) = rule_change_authorized_fixture();
    let session = authenticate(&state).await;
    let (tx, updates) = tokio::sync::broadcast::channel(2);
    let (send, mut recv) = mpsc::channel(4);
    let task = tokio::spawn(forward_rule_changes(
        Arc::clone(&service),
        updates,
        send,
        Arc::new(Semaphore::new(4)),
        state,
        session.clone(),
    ));

    tx.send(default_rule_notice(&session, "rule-initial", 1))
        .unwrap();
    let initial = timeout(Duration::from_secs(2), recv.recv())
        .await
        .expect("initial notice arrives")
        .expect("forwarder active");
    assert!(matches!(initial.message, WireResponse::RuleChanged { .. }));

    revoke(&authority);
    for rev in 2..=5 {
        tx.send(default_rule_notice(&session, "rule-after-revoke", rev))
            .unwrap();
    }

    assert!(timeout(Duration::from_secs(2), recv.recv())
        .await
        .expect("sender closes after revoked lag")
        .is_none());
    timeout(Duration::from_secs(2), task)
        .await
        .expect("forwarder exits on revoked lag")
        .unwrap();
    assert_eq!(tx.receiver_count(), 0);
}

#[tokio::test]
async fn forward_rule_changes_denies_credential_without_conversation_write() {
    for actions in [
        &["machines.read", "agents.read"][..],
        &["sessions.history", "artifacts.read"][..],
    ] {
        let (service, _, _, _) = conversation_support::fixture(
            crate::conversation::application::ConversationLimits::default(),
        );
        let service = Arc::new(service);
        let (state, authority) = fixture(MembershipRole::Member);
        *authority.snapshot.lock().unwrap() =
            snapshot_with(MembershipRole::Member, MembershipStatus::Active, actions);
        let session = authenticate(&state).await;
        let (tx, updates) = tokio::sync::broadcast::channel(8);
        tx.send(default_rule_notice(&session, "rule-no-write", 1))
            .unwrap();

        let (send, mut recv) = mpsc::channel(4);
        timeout(
            Duration::from_secs(2),
            forward_rule_changes(
                Arc::clone(&service),
                updates,
                send,
                Arc::new(Semaphore::new(4)),
                state,
                session,
            ),
        )
        .await
        .expect("missing grant exits immediately");

        assert_eq!(tx.receiver_count(), 0, "{actions:?}");
        assert!(
            timeout(Duration::from_secs(2), recv.recv())
                .await
                .expect("receiver closes")
                .is_none(),
            "{actions:?}"
        );
    }
}

#[tokio::test]
async fn forward_rule_changes_stops_after_revocation_deactivation_or_browser_logout() {
    enum Invalidation {
        RevokeCredential,
        DeactivateMember,
        LogoutBrowserSession,
    }

    for case in [
        Invalidation::RevokeCredential,
        Invalidation::DeactivateMember,
        Invalidation::LogoutBrowserSession,
    ] {
        let (service, _, _, _) = conversation_support::fixture(
            crate::conversation::application::ConversationLimits::default(),
        );
        let service = Arc::new(service);
        let (mut state, authority) = rule_change_authorized_fixture();
        let session = authenticate(&state).await;
        let browser_present = Arc::new(AtomicBool::new(true));
        if matches!(case, Invalidation::LogoutBrowserSession) {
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

        let (tx, updates) = tokio::sync::broadcast::channel(8);
        let (send, mut recv) = mpsc::channel(4);
        let task = tokio::spawn(forward_rule_changes(
            Arc::clone(&service),
            updates,
            send,
            Arc::new(Semaphore::new(4)),
            state,
            session.clone(),
        ));

        tx.send(default_rule_notice(&session, "rule-before-invalidation", 1))
            .unwrap();
        let first = timeout(Duration::from_secs(2), recv.recv())
            .await
            .expect("pre-invalidation notice arrives")
            .expect("forwarder active");
        assert!(matches!(first.message, WireResponse::RuleChanged { .. }));

        match case {
            Invalidation::RevokeCredential => revoke(&authority),
            Invalidation::DeactivateMember => {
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

        tx.send(default_rule_notice(&session, "rule-after-invalidation", 2))
            .unwrap();
        assert!(timeout(Duration::from_secs(2), recv.recv())
            .await
            .expect("receiver closes after invalidation")
            .is_none());
        timeout(Duration::from_secs(2), task)
            .await
            .expect("forwarder exits after invalidation")
            .unwrap();
        assert_eq!(tx.receiver_count(), 0);
    }
}

#[tokio::test]
async fn forward_rule_changes_denies_owner_phone_without_passive_read() {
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

    let phone = nessa_conversation_stores::owner_phone_test_support::fixture().await;
    let (service, _, _, _) = conversation_support::fixture(
        crate::conversation::application::ConversationLimits::default(),
    );
    let service = Arc::new(service);
    let clock = Arc::new(FixedPhoneClock);
    let state = ProductRouteState::new(
        ResourceId::new("gateway").unwrap(),
        OrganizationId::new("org").unwrap(),
        AudienceId::new("gateway").unwrap(),
        crate::product::ProductDependencies {
            verifier: phone.registry.clone(),
            access: phone.registry.clone(),
            clock: clock.clone(),
            policy: Arc::new(CedarPolicyEvaluator::new().unwrap()),
            owner_phone_purpose: phone.registry.clone(),
            owner_phone_policy: Arc::new(
                nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator::new()
                    .unwrap(),
            ),
            owner_phone_receivers: Some(Arc::new(
                nessa_conversation_stores::owner_phone_test_support::ActualHolding(
                    phone.receivers.clone(),
                ),
            )),
            uptime_clock: clock,
            agents: Arc::new(crate::product::shown_agents::stand_in::ListedAgents::default()),
        },
    )
    .with_conversations(Arc::clone(&service));
    assert!(state.reads.passive_read.is_none());

    let (tx, updates) = tokio::sync::broadcast::channel(8);
    tx.send(default_rule_notice(&phone.session, "rule-owner-phone", 1))
        .unwrap();
    let (send, mut recv) = mpsc::channel(4);
    timeout(
        Duration::from_secs(2),
        forward_rule_changes(
            Arc::clone(&service),
            updates,
            send,
            Arc::new(Semaphore::new(4)),
            state,
            phone.session,
        ),
    )
    .await
    .expect("owner phone denied immediately");

    assert_eq!(tx.receiver_count(), 0);
    assert!(timeout(Duration::from_secs(2), recv.recv())
        .await
        .expect("receiver closes")
        .is_none());
}

pub(super) fn stored_conversations() -> (
    tempfile::TempDir,
    Arc<crate::conversation::application::ConversationService>,
) {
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
        crate::conversation::application::ConversationService::new(
            crate::conversation::application::ConversationDependencies {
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
                message_commit_clock: Arc::new(
                    nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
                ),
                clock: Arc::new(conversation_support::TestClock),
                environment: conversation_support::in_process_environment(),
            },
            crate::conversation::application::ConversationLimits::default(),
            None,
        )
        .unwrap(),
    );
    (dir, service)
}

#[tokio::test(flavor = "current_thread")]
async fn serve_session_delivers_rule_change_immediately_after_ready() {
    let (_dir, service) = stored_conversations();
    let (state, _) = rule_change_authorized_fixture();
    let state = state.with_conversations(Arc::clone(&service));
    let (inner_socket, mut peer) = test_socket(None);
    let (release_ready, ready_gate) = oneshot::channel();
    let (ready_sent_tx, ready_sent_rx) = oneshot::channel();
    let socket = ReadyGateSocket {
        inner: inner_socket,
        flushes: 0,
        ready_gate: Some(ready_gate),
        ready_sent: Some(ready_sent_tx),
    };
    let task = tokio::spawn(handle_socket(socket, state));

    let Message::Text(challenge) = timeout(Duration::from_secs(2), peer.message())
        .await
        .expect("challenge arrives")
    else {
        panic!("challenge expected");
    };
    let challenge: Value = serde_json::from_str(&challenge).unwrap();
    peer.input
        .send(Ok(Message::Text(
            json!({
                "type": "req",
                "id": "auth",
                "method": "connection.authenticate",
                "params": {
                    "minVersion": 1,
                    "maxVersion": 1,
                    "nonce": challenge["payload"]["nonce"],
                    "credential": "secret",
                    "client": { "id": "test" },
                    "surface": { "kind": "desktop", "instance": "test" }
                }
            })
            .to_string()
            .into(),
        )))
        .unwrap();

    let ready = timeout(Duration::from_secs(2), peer.message())
        .await
        .expect("ready arrives");
    assert_success(ready, "auth");
    timeout(Duration::from_secs(2), ready_sent_rx)
        .await
        .expect("ready flush paused before serve_authenticated")
        .unwrap();

    let caller = crate::conversation::application::ConversationCaller {
        organization_id: OrganizationId::new("organization").unwrap(),
        principal_id: PrincipalId::new("principal").unwrap(),
        surface_id: "credential".to_owned(),
        action_id: "confirm-rule".to_owned(),
        person: None,
    };
    let outcome = service
        .change_rule(
            caller,
            crate::conversation::application::RuleChangeRequest {
                project_id: crate::conversation::domain::ChannelId::DEFAULT.to_owned(),
                op: crate::conversation::application::RuleChangeOp::Confirm,
                rule_id: None,
                proposal_id: None,
                base_rev: None,
                text: Some("Always keep ledger order".to_owned()),
                source: None,
            },
        )
        .await
        .expect("rule confirmed");
    let expected_rule_id = outcome
        .rule
        .as_ref()
        .expect("confirmed rule returned")
        .id
        .clone();

    let _ = release_ready.send(());

    let Message::Text(frame) = timeout(Duration::from_secs(2), peer.message())
        .await
        .expect("projects.ruleChanged arrives on websocket")
    else {
        panic!("event frame expected");
    };
    let event: Value = serde_json::from_str(&frame).unwrap();
    assert_eq!(event["type"], "event");
    assert_eq!(event["event"], "projects.ruleChanged");
    assert_eq!(event["payload"]["projectId"], "default");
    assert_eq!(event["payload"]["ruleId"], expected_rule_id);
    assert_eq!(event["payload"]["revision"], 1);

    drop(peer);
    timeout(Duration::from_secs(2), task)
        .await
        .expect("socket exits cleanly")
        .unwrap();
}

#[test]
fn rule_changed_push_event_stays_bounded_within_frame() {
    let worst_event = nessa_protocol::protocol::EventFrame::push(
        nessa_contract_sessions::events::PROJECTS_RULE_CHANGED,
        &nessa_contract_sessions::shapes::RuleChanged {
            project_id: "\"".repeat(128),
            rule_id: Some("\"".repeat(64)),
            revision: 9_007_199_254_740_991,
        },
        u64::MAX,
        0,
    )
    .expect("projects.ruleChanged event encodes");
    let wire_len = OutgoingMessage::Event(worst_event)
        .to_wire_text()
        .unwrap()
        .len();
    assert!(wire_len < 1_024);
    assert!(wire_len <= MAX_PAYLOAD_BYTES as usize);
}
