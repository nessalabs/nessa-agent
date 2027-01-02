use super::*;

#[tokio::test]
async fn spec_plugin_006_blocked_app_admitted_nothing() {
    let gateway = with_an_app().await;
    let ask = |peer: &TestPeer, id: &str| {
        peer.input
            .send(Ok(Message::Text(
                json!({ "type": "req", "id": id, "method": "sessions.list", "params": {} })
                    .to_string()
                    .into(),
            )))
            .unwrap()
    };
    let (mut asking, ready) = gateway.sign_in_to(gateway.started_unchecked()).await;
    assert_eq!(ready["ok"], true, "{ready}");
    ask(&asking, "before");
    assert_eq!(text(asking.message().await)["id"], "before");
    let (mut waiting, ready) = gateway.sign_in().await;
    assert_eq!(ready["ok"], true, "{ready}");

    gateway.rule("b1", true);
    ask(&asking, "after");
    assert_eq!(
        closed_for(asking.message().await),
        "authorization_lost",
        "an open session's next request ends it"
    );
    let recheck = tokio::time::timeout(Duration::from_secs(5), waiting.output.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        closed_for(recheck),
        "authorization_lost",
        "a session that asks nothing ends at its recheck"
    );
    let (_, refused) = gateway.sign_in().await;
    assert_eq!(
        refused["error"]["code"], "not_signed_in",
        "a gateway started after the block was stored admits it no more"
    );
    assert!(
        local::AppStore::new(Arc::clone(&gateway.file))
            .app_binding(&CredentialId::new("app-notes").unwrap(), 100)
            .is_ok(),
        "no sweep ran: the credential is live, and the rules alone refuse it"
    );

    let records = gateway.journal.settled(7).await;
    assert!(records.iter().all(|record| {
        record.kind == SessionKind::App
            && record.credential == Some(CredentialId::new("app-notes").unwrap())
            && record.principal.is_some()
    }));
    assert_eq!(denials(&records), ["session.recheck", "sessions.list"]);
    assert_eq!(refusals(&records), ["plugin_blocked"]);

    gateway.rule("b2", false);
    let (_, ready) = gateway.sign_in().await;
    assert_eq!(ready["ok"], true, "{ready}");
}

#[tokio::test]
async fn spec_plugin_006_a_half_removed_apps_sign_in_is_refused_for_that_reason() {
    let gateway = with_an_app().await;
    SqliteAppStore::open(&gateway.database())
        .unwrap()
        .begin_ending(&AppEnding {
            app: ExtensionAppId::new("notes").unwrap(),
            operation_id: "op".into(),
            by: AppsRequester {
                organization_id: "organization".into(),
                principal_id: "owner".into(),
                credential_id: "desktop".into(),
                audience_id: "gateway".into(),
                request_id: "u1".into(),
            },
            blocked_source: None,
            removed: false,
        })
        .unwrap();
    let (_, refused) = gateway.sign_in().await;
    assert_eq!(refused["error"]["code"], "not_signed_in");
    let records = gateway.journal.settled(1).await;
    assert_eq!(refusals(&records), ["plugin_not_installed"]);
}

#[tokio::test]
async fn spec_plugin_006_an_app_blocked_between_its_sign_in_and_its_session_is_journaled() {
    use crate::product::session_journal::SocketJournal;
    let gateway = with_an_app().await;
    let state = gateway.started_unchecked();
    let evidence = CredentialEvidence::new(gateway.secret.clone().into_bytes()).unwrap();
    let Some(Ok(app)) = crate::product::app_session::authenticate(&state, &evidence).await else {
        panic!("the app signs in");
    };
    let journal = SocketJournal::enter(&state, SessionKind::App, app.app_identity().clone())
        .await
        .unwrap();
    gateway.rule("b1", true);
    let (socket, mut peer) = test_socket(None);
    crate::product::app_session::serve(
        socket,
        state,
        app,
        "auth".into(),
        "test".into(),
        Arc::new(journal),
    )
    .await;
    assert_eq!(closed_for(peer.message().await), "authorization_lost");
    let records = gateway.journal.settled(3).await;
    assert_eq!(denials(&records), ["connection.authenticate"]);
}

#[tokio::test]
async fn spec_plugin_006_admission_asks_cedar_one_decision_a_request() {
    let gateway = with_an_app().await;
    let asked = || std::mem::take(&mut *gateway.asked.actions.lock().unwrap());
    asked();
    let (mut peer, ready) = gateway.sign_in_to(gateway.started_unchecked()).await;
    assert_eq!(ready["ok"], true, "{ready}");
    assert_eq!(
        asked(),
        [VersionAction::Install, VersionAction::Install],
        "the sign-in, and the session it opens"
    );
    peer.input
        .send(Ok(Message::Text(
            json!({ "type": "req", "id": "one", "method": "sessions.list", "params": {} })
                .to_string()
                .into(),
        )))
        .unwrap();
    assert_eq!(text(peer.message().await)["id"], "one");
    assert_eq!(asked(), [VersionAction::Install]);

    let gateway = with_an_app_that(PluginRight::IssuesChange).await;
    let board = with_a_board(&gateway, gateway.started_unchecked()).await;
    let (mut peer, ready) = gateway.sign_in_to(board.state.clone()).await;
    assert_eq!(ready["ok"], true, "{ready}");
    let asked = || std::mem::take(&mut *gateway.asked.actions.lock().unwrap());
    asked();
    for (method, params) in [
        ("issues.list", json!({ "projectId": board.own })),
        ("issues.get", json!({ "issueId": board.in_own })),
    ] {
        let answered = asked_of(&mut peer, method, method, params).await;
        assert_eq!(answered["ok"], true, "{answered}");
        assert_eq!(asked(), [VersionAction::Install], "{method}");
    }
}

#[tokio::test]
async fn spec_plugin_006_another_projects_issue_refused_to_an_app_is_journaled() {
    let gateway = with_an_app_that(PluginRight::IssuesChange).await;
    let board = with_a_board(&gateway, gateway.started_unchecked()).await;
    let (mut peer, ready) = gateway.sign_in_to(board.state.clone()).await;
    assert_eq!(ready["ok"], true, "{ready}");
    let own = asked_of(
        &mut peer,
        "own",
        "issues.get",
        json!({ "issueId": board.in_own }),
    )
    .await;
    assert_eq!(own["ok"], true, "{own}");
    let other = json!({ "issueId": board.in_another });
    let refused = asked_of(&mut peer, "other", "issues.get", other).await;
    assert_eq!(refused["error"]["code"], "not_allowed", "{refused}");
    let records = gateway.journal.settled(2).await;
    assert_eq!(denials(&records), ["issues.get"]);
    assert_eq!(records.last().unwrap().kind, SessionKind::App);
}

#[tokio::test]
async fn spec_contract_020_an_app_is_told_whether_a_refused_call_may_have_happened() {
    let mut reached = 0;
    for right in [PluginRight::WindowChange, PluginRight::IssuesChange] {
        let gateway = with_an_app_that(right).await;
        let (mut peer, ready) = gateway
            .sign_in_to(that_opens_references(&gateway).await)
            .await;
        let granted = ready["payload"]["methods"].as_array().unwrap();
        for method in ProductMethod::ALL {
            let name = method.as_str();
            let params = json!({ "nonsense": 1 });
            let refused = asked_of(&mut peer, name, name, params).await;
            if !method.changes() || !granted.contains(&json!(name)) {
                assert_eq!(refused["error"]["applied"], "no", "{refused}");
                reached += usize::from(granted.contains(&json!(name)));
            }
        }
        if right == PluginRight::WindowChange {
            let params = json!({ "kind": "session", "sessionId": NO_CHAT });
            let refused = asked_of(&mut peer, "open", "window.show", params).await;
            assert_eq!(refused["error"]["code"], "not_found", "{refused}");
            assert_eq!(refused["error"]["applied"], "no", "{refused}");
        }
    }
    assert!(reached >= 2, "{reached} reads were routed");
}

#[tokio::test]
async fn spec_appref_001_an_admitted_app_is_answered_by_the_area_as_an_app() {
    let gateway = with_an_app_that(PluginRight::WindowChange).await;
    let state = that_opens_references(&gateway).await;
    let (mut peer, ready) = gateway.sign_in_to(state).await;
    assert_eq!(
        ready["payload"]["methods"],
        json!(["connection.get", "window.openTab", "window.show"])
    );
    let chat = |id: &str| json!({ "kind": "session", "sessionId": id });
    let own = asked_of(&mut peer, "own", "window.show", chat(OWN_CHAT)).await;
    assert_eq!(own["payload"], chat(OWN_CHAT), "{own}");
    for (id, params, code) in [
        ("none", chat(NO_CHAT), "not_found"),
        (
            "kind",
            json!({ "kind": "file", "sessionId": OWN_CHAT }),
            "invalid_request",
        ),
    ] {
        let refused = asked_of(&mut peer, id, "window.show", params).await;
        assert_eq!(refused["error"]["code"], code, "{refused}");
    }
}

#[tokio::test]
async fn spec_appright_007_an_app_reads_spend_and_only_one_that_may_sets_a_limit() {
    use crate::product::budgets::{budgeted, holding, ledger, spend};

    let limit = json!({
        "requestId": "limit-1", "ifRevision": 0, "scope": { "kind": "organization" },
        "period": "month", "limitMicros": 5_000_000
    });
    for (may, changes) in [
        (PluginRight::UsageReadEverywhere, false),
        (PluginRight::UsageChangeEverywhere, true),
    ] {
        let gateway = with_an_app_that(may).await;
        let directory = tempfile::tempdir().unwrap();
        let kept = ledger(&directory);
        holding(&kept).await;
        for n in 10..110 {
            spend(&kept, n, "team", "person", 100).await;
        }
        let shared = Arc::new(kept);
        let state = budgeted(gateway.started_unchecked(), None, Some(shared));
        let state = crate::product::usage::summing(state, None, None);
        let (mut peer, ready) = gateway.sign_in_to(state).await;
        let mut offered = vec![
            "connection.get",
            "usage.getSummary",
            "budgets.list",
            "usage.listModelRequests",
        ];
        if changes {
            offered.extend(["budgets.set", "budgets.delete"]);
        }
        let mut methods: Vec<String> =
            serde_json::from_value(ready["payload"]["methods"].clone()).unwrap();
        methods.sort();
        offered.sort_unstable();
        assert_eq!(methods, offered);

        let past = asked_of(&mut peer, "all", "usage.listModelRequests", json!({})).await;
        assert_eq!(past["error"]["code"], "too_large", "{past}");
        let rows = asked_of(
            &mut peer,
            "rows",
            "usage.listModelRequests",
            json!({ "limit": 2 }),
        )
        .await;
        assert_eq!(
            rows["payload"]["items"].as_array().unwrap().len(),
            2,
            "{rows}"
        );
        let window = json!({ "from": "2026-01-01", "to": "2026-01-02", "by": "organization" });
        let summary = asked_of(&mut peer, "sum", "usage.getSummary", window).await;
        assert_eq!(
            summary["error"]["code"], "unavailable",
            "this gateway keeps no summary, and the call reached the one who says so: {summary}"
        );
        let set = asked_of(&mut peer, "set", "budgets.set", limit.clone()).await;
        let kept = asked_of(&mut peer, "kept", "budgets.list", json!({})).await;
        let limits = kept["payload"]["items"].as_array().unwrap();
        if changes {
            assert_eq!(set["payload"], json!({ "revision": 1 }), "{set}");
            let by = limits[0]["setBy"].as_str().unwrap();
            assert!(by.starts_with("app:"), "{by}");
            let mut gone = limit.clone();
            gone.as_object_mut().unwrap().remove("limitMicros");
            gone["requestId"] = json!("limit-2");
            gone["ifRevision"] = json!(1);
            let removed = asked_of(&mut peer, "gone", "budgets.delete", gone).await;
            assert_eq!(removed["payload"], json!({ "revision": 2 }), "{removed}");
        } else {
            assert_eq!(set["error"]["code"], "not_allowed", "{set}");
            assert!(limits.is_empty(), "{kept}");
            let records = gateway.journal.settled(2).await;
            assert_eq!(denials(&records), ["budgets.set"]);
            let refused = records
                .iter()
                .find(|record| record.event == SessionEvent::Denied)
                .unwrap();
            assert_eq!(refused.target.as_deref(), Some("organization"));
        }
    }
}

#[cfg(unix)]
#[tokio::test]
async fn spec_appright_015_an_app_sees_computers_and_only_one_that_may_forgets_one() {
    use nessa_gateway_machines::remote_gateways::{
        application::{
            AuditUnavailable, RemoteAudit, RemoteCaller, RemoteGateways, RemotePorts, RemoteRecord,
            RemoteStore, StoreFailure,
        },
        domain::{NewRemote, RemoteList},
    };
    use nessa_gateway_machines::{
        devices::application::{Devices, MachineProbe},
        workspaces::{
            application::Workspaces,
            infrastructure::{
                BoatProvider, FileCloudBoxAudit, FileCloudBoxStore, LocalBoxSettings,
            },
        },
        CloudAccountsArea, CloudBoxesArea, KeptRemotesArea, ThisComputerArea,
    };
    use workspace_sdk::testing::MemoryRetiredKeys;

    #[derive(Default)]
    struct Kept(Mutex<RemoteList>, Mutex<Vec<RemoteRecord>>);
    impl RemoteStore for Kept {
        fn load(&self) -> Result<RemoteList, StoreFailure> {
            Ok(self.0.lock().unwrap().clone())
        }
        fn save(&self, list: &RemoteList) -> Result<(), StoreFailure> {
            *self.0.lock().unwrap() = list.clone();
            Ok(())
        }
    }
    impl RemotePorts for Kept {
        fn free(&self, _: &[u16]) -> Option<u16> {
            Some(4000)
        }
    }
    impl RemoteAudit for Kept {
        fn record(&self, record: &RemoteRecord) -> Result<(), AuditUnavailable> {
            self.1.lock().unwrap().push(record.clone());
            Ok(())
        }
    }

    struct Unread;
    impl MachineProbe for Unread {
        fn read(&self) -> Option<nessa_protocol::lease::MachineReport> {
            None
        }
    }

    let reads = [
        "gateway.getHealth",
        "gateway.getReach",
        "gateway.getActivity",
        "machines.getOverview",
        "remoteGateways.list",
        "boxes.getProvider",
        "boxes.list",
    ];
    let changes = [
        "remoteGateways.remove",
        "boxes.setProvider",
        "boxes.wake",
        "boxes.sleep",
        "boxes.rename",
        "boxes.delete",
        "boxes.remove",
    ];
    for (may, changing) in [
        (PluginRight::MachinesReadEverywhere, false),
        (PluginRight::MachinesChangeEverywhere, true),
    ] {
        let gateway = with_an_app_that(may).await;
        let kept = Arc::new(Kept::default());
        let remotes = RemoteGateways::new(
            kept.clone(),
            kept.clone(),
            kept.clone(),
            Arc::new(|| 100),
            Arc::new(|| "box-1".into()),
        );
        remotes
            .add(
                NewRemote {
                    ssh_alias: "box".into(),
                    gateway_id: "far".into(),
                    build_version: "1".into(),
                    credential: "far-secret".into(),
                },
                RemoteCaller {
                    organization_id: "organization".into(),
                    principal_id: "owner".into(),
                    credential_id: "cli".into(),
                },
            )
            .unwrap();
        let place = tempfile::tempdir().unwrap();
        let clouds = CloudAccountsArea {
            workspaces: Workspaces::new(
                Arc::new(LocalBoxSettings),
                Arc::new(BoatProvider {
                    api_base: "https://boat.invalid".into(),
                    image: None,
                    retired: Arc::new(MemoryRetiredKeys::default()),
                }),
                Arc::new(FileCloudBoxAudit::new(place.path().into())),
            ),
        };
        let computer = ThisComputerArea {
            devices: Arc::new(Devices::new(Arc::new(Unread))),
        };
        let kept_remotes = KeptRemotesArea::new(Arc::new(remotes));
        let cloud_boxes = CloudBoxesArea {
            boxes: boxes_stand_in::boxes_over(
                Arc::new(FileCloudBoxStore::new(place.path().join("cloud-boxes"))),
                Arc::default(),
            ),
        };
        let state = gateway
            .started_unchecked()
            .with_areas(cloud_boxes.routes())
            .with_areas(kept_remotes.routes())
            .with_areas(clouds.routes())
            .with_areas(computer.routes());
        let (mut peer, ready) = gateway.sign_in_to(state).await;
        let mut offered = reads.to_vec();
        offered.push("connection.get");
        if changing {
            offered.extend(changes);
        }
        offered.sort_unstable();
        let mut methods: Vec<String> =
            serde_json::from_value(ready["payload"]["methods"].clone()).unwrap();
        methods.sort();
        assert_eq!(methods, offered);

        for method in [
            "gateway.getHealth",
            "gateway.getReach",
            "gateway.getActivity",
            "machines.getOverview",
        ] {
            let read = asked_of(&mut peer, method, method, json!({})).await;
            assert_eq!(read["ok"], true, "{read}");
        }
        let far = asked_of(&mut peer, "far", "remoteGateways.list", json!({})).await;
        assert_eq!(
            far["payload"]["items"][0]["remoteGatewayId"], "box-1",
            "{far}"
        );
        assert!(!far.to_string().contains("far-secret"), "{far}");
        let key = asked_of(
            &mut peer,
            "key",
            "remoteGateways.getCredential",
            json!({ "remoteGatewayId": "box-1" }),
        )
        .await;
        assert_eq!(key["error"]["code"], "not_allowed", "{key}");

        for method in &changes[1..] {
            let (params, admitted) = match method {
                &"boxes.setProvider" => {
                    (json!({ "cloud": "agent37" }), "box_provider_not_connected")
                }
                _ => (json!({}), "invalid_request"),
            };
            let answer = asked_of(&mut peer, method, method, params).await;
            let code = if changing { admitted } else { "not_allowed" };
            assert_eq!(answer["error"]["code"], code, "{method}: {answer}");
        }
        let gone = asked_of(
            &mut peer,
            "gone",
            "remoteGateways.remove",
            json!({ "remoteGatewayId": "box-1" }),
        )
        .await;
        let after = asked_of(&mut peer, "after", "remoteGateways.list", json!({})).await;
        let left = after["payload"]["items"].as_array().unwrap().len();
        let records = kept.1.lock().unwrap().clone();
        if changing {
            assert_eq!(gone["payload"]["remoteGatewayId"], "box-1", "{gone}");
            assert_eq!((left, records.len()), (0, 2));
            assert!(records[1].caller.principal_id.starts_with("app:"));
        } else {
            assert_eq!(gone["error"]["code"], "not_allowed", "{gone}");
            assert_eq!((left, records.len()), (1, 1));
        }
    }
}

#[tokio::test]
async fn an_app_that_may_is_told_when_its_gateway_has_no_such_method() {
    for (may, method) in [
        (PluginRight::MachinesReadEverywhere, "boxes.list"),
        (PluginRight::UsageReadEverywhere, "budgets.list"),
    ] {
        let gateway = with_an_app_that(may).await;
        let state = gateway.started_unchecked();
        let (mut peer, _) = gateway.sign_in_to(state).await;
        let answer = asked_of(&mut peer, "none", method, json!({})).await;
        assert_eq!(answer["error"]["code"], "not_supported", "{answer}");
    }
}

#[cfg(unix)]
#[tokio::test]
async fn spec_appright_015_a_box_change_is_kept_under_the_apps_name() {
    use boxes_stand_in::{boxes_over, Kept};
    use nessa_cloud_box_core::Life;
    use nessa_gateway_machines::workspaces::{
        application::{CloudBoxAction, CloudBoxStore},
        domain::{
            AccountName, Cloud, CloudBoxId, CloudBoxName, CloudBoxRecord, MadeFor, MadeFrom, Power,
        },
        infrastructure::FileCloudBoxStore,
    };

    let id = "0b9d2f3e-1c4a-4f6b-8a7d-2e5c9f1b3a40";
    let held = CloudBoxId::parse(id).unwrap();
    let folder = tempfile::tempdir().unwrap();
    let store = Arc::new(FileCloudBoxStore::new(folder.path().join("cloud-boxes")));
    store
        .save(&CloudBoxRecord {
            box_id: held,
            name: CloudBoxName::new("Cloud box").unwrap(),
            cloud: Cloud::Boat,
            account: AccountName::parse("login:saurav").unwrap(),
            made_from: MadeFrom {
                template: "small".into(),
                environment: "nessa".into(),
            },
            life: Life::begun(),
            url: None,
            made_for: MadeFor::Person,
            power: Power::MayRun,
            created_at_ms: 1,
            updated_at_ms: 1,
        })
        .unwrap();
    let kept = Arc::new(Kept::default());
    let boxes = boxes_over(store, kept.clone());

    let gateway = with_an_app_that(PluginRight::MachinesChangeEverywhere).await;
    let state = gateway.started_unchecked();
    let area = nessa_gateway_machines::CloudBoxesArea { boxes };
    let state = state.with_areas(area.routes());
    let (mut peer, _) = gateway.sign_in_to(state).await;
    let listed = asked_of(&mut peer, "list", "boxes.list", json!({})).await;
    assert_eq!(listed["payload"]["complete"], true, "{listed}");
    let gone = asked_of(&mut peer, "gone", "boxes.delete", json!({ "boxId": id })).await;
    assert_eq!(gone["error"]["code"], "box_in_use", "{gone}");
    let records = kept.0.lock().unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].action, CloudBoxAction::RemoveRefused);
    assert!(records[0].initiator.starts_with("app:"), "{records:?}");
}

#[tokio::test]
async fn spec_appright_017_a_terminal_change_is_journaled_first_or_not_made() {
    use nessa_contract_desk::methods::{TerminalsClose, TerminalsRename, TerminalsWrite};

    let gateway = with_an_app_that(PluginRight::TerminalsChangeEverywhere).await;
    let terminal = Arc::new(OneTerminal::default());
    let routes = Routes::new()
        .on::<TerminalsWrite, _>(&terminal)
        .on::<TerminalsRename, _>(&terminal)
        .on::<TerminalsClose, _>(&terminal);
    let state = gateway.started_unchecked().with_areas(routes);
    let (mut peer, ready) = gateway.sign_in_to(state).await;
    let mut methods: Vec<String> =
        serde_json::from_value(ready["payload"]["methods"].clone()).unwrap();
    methods.sort();
    assert_eq!(
        methods,
        [
            "connection.get",
            "terminals.close",
            "terminals.rename",
            "terminals.write"
        ]
    );
    let changes = |id: &str| {
        [
            (
                "terminals.write",
                json!({ "terminalId": id, "data": "c2VjcmV0" }),
            ),
            (
                "terminals.rename",
                json!({ "terminalId": id, "title": "x" }),
            ),
            ("terminals.close", json!({ "terminalId": id })),
        ]
    };
    let unknown = format!("t_{}", "a".repeat(32));
    let [typed, ..] = changes(&unknown);
    assert_eq!(
        code_asked(&mut peer, "type", typed.0, typed.1).await,
        "terminal_not_found"
    );
    let records = gateway.journal.settled(3).await;
    let kept = &records[1];
    assert_eq!(kept.event, SessionEvent::Allowed);
    assert_eq!(kept.method.as_deref(), Some("terminals.write"));
    let app = kept.app.as_ref().unwrap();
    assert_eq!(app.acts_for.as_str(), "owner");
    assert_eq!(kept.target.as_deref(), Some(unknown.as_str()));
    assert!(!format!("{records:?}").contains("c2VjcmV0"));
    assert_eq!(denials(&records), ["terminals.write"]);

    let told = || terminal.told.load(std::sync::atomic::Ordering::SeqCst);
    for (method, params) in changes(OPEN_TERMINAL) {
        assert_eq!(
            code_asked(&mut peer, method, method, params).await,
            "answered"
        );
    }
    assert_eq!(told(), 3);
    gateway
        .journal
        .broken
        .store(true, std::sync::atomic::Ordering::SeqCst);
    for (method, params) in changes(OPEN_TERMINAL) {
        assert_eq!(
            code_asked(&mut peer, method, method, params).await,
            "audit_unavailable"
        );
    }
    assert_eq!(told(), 3);
}
