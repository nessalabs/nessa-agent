use super::*;

async fn with_voice_and_chats(
    gateway: &Gateway,
) -> (
    ProductRouteState,
    Arc<super::voice_tests::Memory>,
    Arc<super::voice_tests::Kept>,
    String,
) {
    use nessa_conversation_stores::infrastructure::CedarConversationAccessPolicy;

    let (calls, memory, kept) = super::voice_tests::voice();
    let state = gateway.started_unchecked();
    let evidence = CredentialEvidence::new(gateway.secret.clone().into_bytes()).unwrap();
    let Some(Ok(app)) = crate::product::app_session::authenticate(&state, &evidence).await
    else {
        panic!("the app signs in");
    };
    let context = app.app_identity().context();
    let own = context.principal_id().as_str().to_owned();
    let made_for = owned_conversation(MADE_FOR_CHAT, "owner")
        .in_project_made_for(Some(context.principal_id().clone()));
    let state = state.with_passive_read(
        Arc::new(UnpairedBinding),
        repository_of(vec![
            owned_conversation(OWN_CHAT, &own),
            made_for,
            owned_conversation(PERSONS_CHAT, "owner"),
            deleted_conversation(DELETED_CHAT, &own),
        ]),
        Arc::new(GrantedConversation(OWN_CHAT.into())),
        Arc::new(
            CedarConversationAccessPolicy::new()
                .unwrap()
                .with_apps(Arc::new(ReachesNow(Arc::new(local::AppStore::new(
                    Arc::clone(&gateway.file),
                ))))),
        ),
    );
    let state = crate::product::chat_access::tests::with_calls(&state, calls);
    (state, memory, kept, own)
}

#[tokio::test]
async fn spec_appright_018_an_app_calls_about_a_chat_it_may_use_and_no_other() {
    let gateway =
        with_an_app_given(PluginRight::VoiceChangeEverywhere, &[PluginRight::SessionsChange]).await;
    let (state, memory, kept, own) = with_voice_and_chats(&gateway).await;
    let (mut peer, _) = gateway.sign_in_to(state).await;
    let about = |chat: &str| json!({ "sessionId": chat });
    assert_eq!(
        code_asked(&mut peer, "none", "voice.startCall", about(OWN_CHAT)).await,
        "voice_key_missing"
    );
    *memory.0.lock().unwrap() = Some(b"sk-never-answered".to_vec());
    let status = asked_of(&mut peer, "status", "voice.getStatus", json!({})).await;
    assert_eq!(status["payload"]["keySaved"], true, "{status}");
    let call = asked_of(&mut peer, "call", "voice.startCall", about(OWN_CHAT)).await;
    assert_eq!(call["payload"]["clientSecret"], "ek_route", "{call}");
    assert!(!format!("{status}{call}").contains("sk-never-answered"));
    assert_eq!(
        code_asked(&mut peer, "made", "voice.startCall", about(MADE_FOR_CHAT)).await,
        "answered"
    );
    let callers: Vec<_> = kept
        .0
        .lock()
        .unwrap()
        .iter()
        .map(|record| record.caller.principal_id.clone())
        .collect();
    assert!(!callers.is_empty());
    assert!(callers.iter().all(|caller| *caller == own), "{callers:?}");

    let missing = "0a8f1f39-6f0e-4b3c-9d0e-2f6c1f0f7cff";
    for (id, params, code) in [
        (
            "null-place",
            json!({ "place": null, "sessionId": OWN_CHAT }),
            "not_allowed",
        ),
        ("deleted", about(DELETED_CHAT), "session_not_found"),
        ("persons", about(PERSONS_CHAT), "session_not_found"),
        ("missing", about(missing), "session_not_found"),
        ("place", json!({ "place": "decisions" }), "not_allowed"),
    ] {
        assert_eq!(
            code_asked(&mut peer, id, "voice.startCall", params).await,
            code
        );
    }
    assert_eq!(kept.0.lock().unwrap().len(), callers.len());
    let journaled = gateway.journal.settled(7).await;
    assert_eq!(denials(&journaled), ["voice.startCall"; 6]);
    assert!(journaled.iter().any(|record| record.app.is_some() && record.target.as_deref() == Some(PERSONS_CHAT)));
}

#[tokio::test]
async fn spec_appright_018_without_a_right_to_change_chats_no_call_is_about_one() {
    for also in [&[][..], &[PluginRight::SessionsReadEverywhere]] {
        let gateway = with_an_app_given(PluginRight::VoiceChangeEverywhere, also).await;
        let (state, memory, kept, _) = with_voice_and_chats(&gateway).await;
        *memory.0.lock().unwrap() = Some(b"sk-never-answered".to_vec());
        let (mut peer, ready) = gateway.sign_in_to(state).await;
        let offered = ready["payload"]["methods"].to_string();
        assert!(offered.contains("voice.getStatus"), "{offered}");
        assert!(!offered.contains("voice.startCall"), "{offered}");
        for chat in [OWN_CHAT, MADE_FOR_CHAT] {
            let about = json!({ "sessionId": chat });
            assert_eq!(
                code_asked(&mut peer, chat, "voice.startCall", about).await,
                "not_allowed"
            );
        }
        assert!(kept.0.lock().unwrap().is_empty());
    }
}

#[tokio::test]
async fn spec_appright_018_a_right_to_every_chat_calls_about_the_persons() {
    let gateway = with_an_app_given(
        PluginRight::VoiceChangeEverywhere,
        &[PluginRight::SessionsChangeEverywhere],
    )
    .await;
    let (state, memory, _, _) = with_voice_and_chats(&gateway).await;
    *memory.0.lock().unwrap() = Some(b"sk-never-answered".to_vec());
    let (mut peer, _) = gateway.sign_in_to(state).await;
    for (chat, answer) in [
        (PERSONS_CHAT, "answered"),
        (OWN_CHAT, "answered"),
        (DELETED_CHAT, "session_not_found"),
    ] {
        let about = json!({ "sessionId": chat });
        assert_eq!(
            code_asked(&mut peer, chat, "voice.startCall", about).await,
            answer
        );
    }
}

#[tokio::test]
async fn spec_appref_001_an_app_without_the_window_has_nothing_opened() {
    let gateway = with_an_app_that(PluginRight::SessionsChange).await;
    let state = that_opens_references(&gateway).await;
    let (mut peer, _) = gateway.sign_in_to(state).await;
    let refused = asked_of(
        &mut peer,
        "own",
        "window.show",
        json!({ "kind": "session", "sessionId": OWN_CHAT }),
    )
    .await;
    assert_eq!(refused["error"]["code"], "not_allowed", "{refused}");
    let records = gateway.journal.settled(2).await;
    assert_eq!(denials(&records), ["window.show"]);
}

fn deleted_conversation(id: &str, owner: &str) -> crate::conversation::domain::Conversation {
    let deletion = crate::conversation::domain::ConversationDeletion::new(
        OrganizationId::new("organization").unwrap(),
        PrincipalId::new(owner).unwrap(),
        "panel".into(),
        "delete".into(),
        2,
    )
    .unwrap();
    owned_conversation(id, owner).deleted(deletion).unwrap()
}

#[tokio::test]
async fn spec_appchats_005_a_change_refused_to_an_app_is_journaled_and_a_read_is_not() {
    let gateway = with_an_app_that(PluginRight::SessionsChangeEverywhere).await;
    let board = with_a_board(&gateway, gateway.started_unchecked()).await;
    let (mut peer, ready) = gateway.sign_in_to(board.state.clone()).await;
    assert_eq!(ready["ok"], true, "{ready}");
    let chat = json!({ "sessionId": PERSONS_CHAT });
    assert_eq!(
        code_asked(&mut peer, "read", "sessions.get", chat).await,
        "session_not_found"
    );
    let send = json!({
        "sessionId": PERSONS_CHAT, "requestId": "s1", "turnId": "s1", "text": "hello",
        "attachments": [], "files": []
    });
    assert_eq!(
        code_asked(&mut peer, "send", "sessions.send", send).await,
        "session_not_found"
    );
    let stop = json!({
        "sessionId": PERSONS_CHAT, "requestId": "x1", "turnId": "s1"
    });
    assert_eq!(
        code_asked(&mut peer, "stop", "turns.stop", stop).await,
        "session_not_found"
    );
    let fork = json!({
        "sessionId": "0a8f1f39-6f0e-4b3c-9d0e-2f6c1f0f7c12",
        "sourceSessionId": PERSONS_CHAT, "requestId": "f1"
    });
    assert_eq!(
        code_asked(&mut peer, "fork", "sessions.fork", fork).await,
        "session_not_found"
    );
    let records = gateway.journal.settled(4).await;
    assert_eq!(
        denials(&records),
        ["sessions.fork", "sessions.send", "turns.stop"]
    );
    for record in records
        .iter()
        .filter(|record| record.event == SessionEvent::Denied)
    {
        let app = record.app.as_ref().unwrap();
        assert_eq!(app.acts_for.as_str(), "owner");
        assert_eq!(record.target.as_deref(), Some(PERSONS_CHAT));
    }
}

fn hooked(gateway: &Gateway) -> (ProductRouteState, std::path::PathBuf) {
    struct Now;
    impl nessa_auth::application::ports::Clock for Now {
        fn unix_milliseconds(&self) -> u64 {
            1
        }
    }
    let folder = gateway.folder.path().join("hooks");
    let hooks = nessa_gateway_machines::agents::infrastructure::NativeHooksPreferences::open(
        folder.clone(),
        Arc::new(Now),
    )
    .unwrap();
    struct RegistryCallerKinds(Arc<SignInStore>);
    impl nessa_gateway_machines::agents::application::CallerKindSource for RegistryCallerKinds {
        fn caller_kind(&self, principal_id: &str) -> &'static str {
            match self.0.principal_kind(principal_id) {
                Ok(Some(nessa_auth::domain::PrincipalKind::Human)) => "person",
                Ok(Some(nessa_auth::domain::PrincipalKind::Agent)) => "agent",
                Ok(Some(nessa_auth::domain::PrincipalKind::Integration)) => "integration",
                Ok(Some(nessa_auth::domain::PrincipalKind::Gateway)) => "gateway",
                _ => "unknown",
            }
        }
    }
    let state = gateway.started_unchecked();
    let state = answering_agents(
        state,
        choosing(hooks),
        Arc::new(RegistryCallerKinds(gateway.registry.clone())),
    );
    (state, folder.join("audit").join("native-hooks"))
}

#[tokio::test]
async fn spec_appright_011_an_app_that_sees_agents_changes_none() {
    let gateway = with_an_app_that(PluginRight::AgentsRead).await;
    let (state, audit) = hooked(&gateway);
    let (mut peer, ready) = gateway.sign_in_to(state).await;
    assert_eq!(
        ready["payload"]["methods"],
        json!([
            "agents.list",
            "agents.listDetails",
            "agents.follow",
            "agents.listRuntimes",
            "connection.get"
        ])
    );
    for method in ["agents.listDetails", "agents.listRuntimes"] {
        assert_eq!(
            code_asked(&mut peer, method, method, json!({})).await,
            "answered"
        );
    }
    let on = json!({ "requestId": "h1", "agent": "claude", "enabled": true });
    assert_eq!(
        code_asked(&mut peer, "set", "agents.setNativeHooks", on).await,
        "not_allowed"
    );
    assert!(!audit.exists() || std::fs::read_dir(&audit).unwrap().next().is_none());
    let records = gateway.journal.settled(2).await;
    assert_eq!(denials(&records), ["agents.setNativeHooks"]);
    let denied = records.last().unwrap();
    assert_eq!(denied.app.as_ref().unwrap().acts_for.as_str(), "owner");
    assert_eq!(denied.target.as_deref(), Some("claude"));
}

#[tokio::test]
async fn spec_appright_011_an_app_that_changes_agents_is_recorded_as_itself() {
    let gateway = with_an_app_that(PluginRight::AgentsChangeEverywhere).await;
    let (state, audit) = hooked(&gateway);
    let (mut peer, ready) = gateway.sign_in_to(state).await;
    assert_eq!(ready["ok"], true, "{ready}");
    for method in ["agents.listDetails", "agents.setNativeHooks"] {
        assert!(
            ready["payload"]["methods"]
                .as_array()
                .unwrap()
                .contains(&json!(method)),
            "{ready}"
        );
    }
    assert_eq!(
        code_asked(&mut peer, "see", "agents.listDetails", json!({})).await,
        "answered"
    );
    let on = json!({ "requestId": "h1", "agent": "claude", "enabled": true });
    let set = asked_of(&mut peer, "set", "agents.setNativeHooks", on).await;
    assert_eq!(set["payload"]["enabled"], true, "{set}");
    let principal = local::AppStore::new(Arc::clone(&gateway.file))
        .app_principal_for(
            &OrganizationId::new("organization").unwrap(),
            &AudienceId::new("gateway").unwrap(),
            &ExtensionAppId::new("notes").unwrap(),
        )
        .unwrap();
    let initiators: Vec<Value> = std::fs::read_dir(audit)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|kind| kind == "json"))
        .map(|path| {
            let record: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
            record["initiator"].clone()
        })
        .collect();
    assert_eq!(initiators.len(), 2);
    for initiator in initiators {
        assert_eq!(initiator["kind"], "integration", "{initiator}");
        assert!(
            initiator.to_string().contains(principal.as_str()),
            "{initiator}"
        );
    }
}

#[tokio::test]
async fn spec_appright_012_an_app_that_sees_its_project_sees_no_other_and_changes_none() {
    let gateway = with_an_app_that(PluginRight::ProjectsRead).await;
    let board = with_a_board(&gateway, gateway.started_unchecked()).await;
    let state = crate::product::chat_access::tests::with_sessions_area(&board.state);
    let (mut peer, ready) = gateway.sign_in_to(state).await;
    assert_eq!(ready["ok"], true, "{ready}");
    let listed = asked_of(&mut peer, "list", "projects.list", json!({})).await;
    let channels = listed["payload"]["items"].as_array().unwrap();
    assert_eq!(channels.len(), 1, "{listed}");
    assert_eq!(channels[0]["projectId"], json!(board.own), "{listed}");
    for (id, project, answer) in [
        ("r1", &board.own, "answered"),
        ("r2", &board.another, "not_allowed"),
    ] {
        let rules = json!({ "projectId": project });
        assert_eq!(
            code_asked(&mut peer, id, "projects.listRules", rules).await,
            answer
        );
    }
    let on = json!({ "requestId": "c1", "projectId": board.own, "on": true });
    assert_eq!(
        code_asked(&mut peer, "c1", "projects.setCoordinator", on).await,
        "not_allowed"
    );
    let records = gateway.journal.settled(3).await;
    assert_eq!(
        denials(&records),
        ["projects.listRules", "projects.setCoordinator"]
    );
    let denied = records.last().unwrap();
    assert_eq!(denied.target.as_deref(), Some(board.own.as_str()));
}

#[tokio::test]
async fn spec_appright_012_an_app_that_changes_all_projects_makes_one_for_its_person() {
    let gateway = with_an_app_that(PluginRight::ProjectsChangeEverywhere).await;
    let board = with_a_board(&gateway, gateway.started_unchecked()).await;
    let (mut peer, ready) = gateway.sign_in_to(board.state.clone()).await;
    assert_eq!(ready["ok"], true, "{ready}");
    let on = json!({ "requestId": "c1", "projectId": board.another, "on": true });
    assert_eq!(
        code_asked(&mut peer, "c1", "projects.setCoordinator", on).await,
        "answered"
    );
    let new = json!({ "requestId": "n1", "name": "Made", "agent": "claude", "model": "test" });
    let made = asked_of(&mut peer, "n1", "projects.create", new.clone()).await;
    assert_eq!(made["ok"], true, "{made}");
    assert_eq!(
        made["payload"]["project"]["owner"],
        json!({ "kind": "person", "id": "owner" }),
        "{made}"
    );
    let listed = asked_of(&mut peer, "list", "projects.list", json!({})).await;
    assert!(
        listed["payload"]["items"].as_array().unwrap().len() >= 3,
        "{listed}"
    );
    let mut team = new.clone();
    team["requestId"] = json!("n2");
    team["owner"] = json!({ "kind": "group", "id": "team" });
    let mut tracked = new;
    tracked["requestId"] = json!("n3");
    tracked["issues"] = json!({ "kind": "github", "repository": "a/b" });
    let mut full = tracked.clone();
    full.as_object_mut().unwrap().remove("issues");
    full["requestId"] = json!("n4");
    full["approvalMode"] = json!("full");
    for (id, params) in [("n2", team), ("n3", tracked), ("n4", full)] {
        assert_eq!(
            code_asked(&mut peer, id, "projects.create", params).await,
            "not_allowed",
            "{id}"
        );
    }
    let nowhere = if cfg!(windows) {
        "C:/no/such/folder"
    } else {
        "/no/such/folder"
    };
    let missing = json!({ "requestId": "n5", "name": "Gone", "agent": "claude", "model": "test", "folder": nowhere });
    assert_eq!(
        code_asked(&mut peer, "n5", "projects.create", missing).await,
        "project_folder_not_found"
    );
    let records = gateway.journal.settled(5).await;
    assert_eq!(denials(&records), ["projects.create"; 4]);
    let denied = records.last().unwrap();
    assert_eq!(denied.target.as_deref(), Some(nowhere));
}

#[tokio::test]
async fn spec_appright_013_everything_offers_each_open_method_and_none_of_the_persons_own() {
    use crate::product::method_list::ProductMethod;
    let gateway = with_an_app_that(PluginRight::Everything).await;
    let board = with_a_board(&gateway, gateway.started_unchecked()).await;
    let (mut peer, ready) = gateway.sign_in_to(board.state.clone()).await;
    let served = crate::product::chat_access::tests::with_sessions_area(&board.state);
    let waiting = served.methods_not_set_up();
    let open: Vec<_> = ProductMethod::ALL
        .iter()
        .filter(|method| method.right().is_some() || method.every_caller())
        .map(|method| method.as_str())
        .filter(|method| !waiting.contains(method))
        .collect();
    assert_eq!(ready["payload"]["methods"], json!(open), "{ready}");
    assert_eq!(
        code_asked(&mut peer, "l", "projects.list", json!({})).await,
        "answered"
    );
    for method in [
        "credentials.list",
        "plugins.setPermission",
        "agentAccounts.list",
        "reviews.answer",
    ] {
        assert_eq!(
            code_asked(&mut peer, method, method, json!({})).await,
            "not_allowed",
            "{method}"
        );
    }
}

#[tokio::test]
async fn spec_appchats_004_a_permission_turned_off_ends_a_session_at_its_next_call() {
    let gateway = with_an_app_that(PluginRight::SessionsChangeEverywhere).await;
    let board = with_a_board(&gateway, gateway.started_unchecked()).await;
    let (mut peer, ready) = gateway.sign_in_to(board.state.clone()).await;
    assert_eq!(ready["ok"], true, "{ready}");
    for (id, method) in [("l1", "sessions.list"), ("o1", "sessions.listAll")] {
        assert_eq!(
            code_asked(&mut peer, id, method, json!({})).await,
            "answered"
        );
    }
    gateway.turn_off();
    peer.input
        .send(Ok(Message::Text(
            json!({ "type": "req", "id": "o2", "method": "sessions.listAll", "params": {} })
                .to_string()
                .into(),
        )))
        .unwrap();
    assert_eq!(closed_for(peer.message().await), "credential_revoked");
}

#[tokio::test]
async fn spec_plugin_006_an_issue_call_of_an_app_with_no_project_is_journaled() {
    let gateway = with_an_app_that(PluginRight::IssuesChange).await;
    let state = with_work_areas(gateway.started_unchecked());
    let (mut peer, _) = gateway.sign_in_to(state).await;
    assert_eq!(
        code_asked(&mut peer, "list", "issues.list", json!({})).await,
        "not_allowed"
    );
    drop(peer);
    let records = gateway.journal.settled(3).await;
    assert_eq!(denials(&records), ["issues.list"]);
}

struct PolicyLostMeanwhile {
    unreadable: Unreadable,
    area: IssuesArea,
}

#[async_trait::async_trait]
impl Handle<IssuesGet> for PolicyLostMeanwhile {
    async fn handle(
        &self,
        caller: &Caller,
        params: IssuesGetParams,
    ) -> Result<IssuesGetResult, Refused<IssuesGetError>> {
        self.unreadable
            .store(true, std::sync::atomic::Ordering::SeqCst);
        Handle::<IssuesGet>::handle(&self.area, caller, params).await
    }
}

#[tokio::test]
async fn spec_plugin_006_an_issue_call_policy_cannot_answer_is_not_a_refusal() {
    let gateway = with_an_app_that(PluginRight::IssuesChange).await;
    let board = with_a_board(&gateway, gateway.started_unchecked()).await;
    let cut_off = PolicyLostMeanwhile {
        unreadable: gateway.unreadable.clone(),
        area: issues_area(&board.state),
    };
    let state = board
        .state
        .with_only_area(Routes::new().on::<IssuesGet, _>(&Arc::new(cut_off)));
    let (mut peer, _) = gateway.sign_in_to(state).await;
    assert_eq!(
        code_asked(
            &mut peer,
            "read",
            "issues.get",
            json!({ "issueId": board.in_own })
        )
        .await,
        "unavailable"
    );
    drop(peer);
    let records = gateway.journal.settled(2).await;
    assert!(denials(&records).is_empty(), "{records:?}");
}
