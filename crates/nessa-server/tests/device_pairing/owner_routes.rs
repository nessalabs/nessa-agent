use super::product_client::ProductClient;
use super::support::{pending, Fixture, Time, WAIT};
use nessa_auth::{
    application::{
        credential_admin::{
            CredentialIssuePurpose, IssueCredentialOutcome, IssueCredentialRequest,
        },
        dto::{
            CredentialGrantDto, MembershipInputDto, MembershipRoleDto, MembershipStateDto,
            PrincipalInputDto, PrincipalKindDto, ResourceDto,
        },
    },
    domain::{AudienceId, OrganizationId, ResourceId},
};
use nessa_auth_adapters::cedar::CedarPolicyEvaluator;
use nessa_auth_pairing::{
    adapters::pairing::{ManualCode, OsEntropy},
    application::pairing::PairingStore,
    domain::pairing::{ConsentClass, InvitationId, PairingPhase},
};
use nessa_device_pairing::tunnel::application::TunnelMode;
use nessa_device_pairing::{
    application::{
        AccountDevices, AccountDevicesChoice, LinkingApply, LinkingCaller, LinkingChange,
        LinkingError, NativeLinking, SavedTunnel, TunnelChange, TunnelRequest,
    },
    infrastructure::PairingOwnerCommands,
};
use nessa_protocol::pairing::wire::NativePairingStatus;
use nessa_protocol::relay::{RelayAddress, DEFAULT_NATIVE_RELAY};
use nessa_protocol::tunnel::TunnelAddress;
use nessa_server::{
    app::dependencies::RuntimeDependencies,
    product::{ProductDependencies, ProductRouteState},
    server::entrypoint::http,
};
use nessa_session_view::fence_capture::{FenceCapture, FenceCaptureError};
use nessa_sync_client::pairing::NativeEnrollmentClient;
use serde_json::{json, Value};
use std::{
    net::{SocketAddr, TcpStream},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

pub(super) struct Linking {
    asked: std::sync::Mutex<Vec<(LinkingCaller, bool)>>,
    tunnels: std::sync::Mutex<Vec<TunnelRequest>>,
    pub(super) devices: AccountDevicesChoice,
    answer: Result<LinkingApply, LinkingError>,
}

impl Linking {
    pub(super) fn answering(answer: Result<LinkingApply, LinkingError>) -> Arc<Self> {
        Arc::new(Self {
            asked: std::sync::Mutex::new(Vec::new()),
            tunnels: std::sync::Mutex::new(Vec::new()),
            devices: AccountDevicesChoice::default(),
            answer,
        })
    }
    fn asked(&self) -> Vec<(LinkingCaller, bool)> {
        self.asked.lock().unwrap().clone()
    }
}

impl NativeLinking for Linking {
    fn set(
        &self,
        caller: LinkingCaller,
        enabled: bool,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<LinkingChange, LinkingError>> + Send + '_>,
    > {
        self.asked.lock().unwrap().push((caller, enabled));
        let answer = self
            .answer
            .map(|applies| LinkingChange { enabled, applies });
        Box::pin(async move { answer })
    }

    fn set_tunnel(
        &self,
        _caller: LinkingCaller,
        request: TunnelRequest,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<TunnelChange, LinkingError>> + Send + '_>,
    > {
        let answer = self.answer.map(|applies| TunnelChange {
            enabled: request.enabled,
            mode: request.mode.unwrap_or(TunnelMode::Quick),
            applies,
        });
        self.tunnels.lock().unwrap().push(request);
        Box::pin(async move { answer })
    }

    fn tunnel(
        &self,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<SavedTunnel, LinkingError>> + Send + '_>,
    > {
        let answer = self.answer.map(|_| SavedTunnel {
            enabled: true,
            mode: TunnelMode::Named,
            hostname: Some(TunnelAddress::try_from("https://g.example.com".to_owned()).unwrap()),
            has_token: true,
            ingress: "127.0.0.1:47651".parse().unwrap(),
        });
        Box::pin(async move { answer })
    }

    fn account_devices(&self) -> AccountDevices {
        self.devices.get()
    }

    fn set_account_devices(
        &self,
        _caller: LinkingCaller,
        _request_id: String,
        devices: AccountDevices,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<AccountDevices, LinkingError>> + Send + '_>,
    > {
        let answer = self.answer.map(|_| {
            self.devices.set(devices);
            devices
        });
        Box::pin(async move { answer })
    }
}

pub(super) async fn serve(fixture: &Fixture, pairing: bool) -> SocketAddr {
    serve_with(fixture, pairing, None).await
}

pub(super) async fn serve_with(
    fixture: &Fixture,
    pairing: bool,
    linking: Option<Arc<Linking>>,
) -> SocketAddr {
    serve_relaying(fixture, pairing, linking, None).await
}

async fn serve_relaying(
    fixture: &Fixture,
    pairing: bool,
    linking: Option<Arc<Linking>>,
    relay: Option<RelayAddress>,
) -> SocketAddr {
    let mut state = ProductRouteState::new(
        ResourceId::new("gateway").unwrap(),
        OrganizationId::new("org").unwrap(),
        AudienceId::new("gateway").unwrap(),
        ProductDependencies {
            owner_phone_purpose: fixture.devices.clone(),
            owner_phone_policy: Arc::new(
                nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator::new()
                    .unwrap(),
            ),
            owner_phone_receivers: None,
            verifier: fixture.registry.clone(),
            access: fixture.registry.clone(),
            clock: Arc::new(Time),
            policy: Arc::new(CedarPolicyEvaluator::new().unwrap()),
            uptime_clock: RuntimeDependencies::default().clock,
            agents: Arc::new(
                nessa_gateway::product::shown_agents::stand_in::ListedAgents::default(),
            ),
        },
    )
    .with_build_version(nessa_gateway_host::env::VERSION);
    if pairing {
        state = state.with_pairing(Arc::new(PairingOwnerCommands::new(
            fixture.gateway.clone(),
            Arc::new(|| {
                Box::new(OsEntropy)
                    as Box<dyn nessa_auth_pairing::adapters::pairing::PairingEntropy>
            }),
        )));
    }
    if let Some(linking) = &linking {
        state = state.with_account_devices(linking.devices.clone());
    }
    let pairing = state.linking.commands.clone();
    let area = nessa_gateway_machines::DeviceLinkingArea {
        gateway: state.gateway.clone(),
        pairing: pairing.map(|commands| commands as Arc<dyn nessa_gateway_machines::OwnersPairing>),
        linking: linking.map(|linking| linking as Arc<dyn NativeLinking>),
        served: nessa_device_pairing::application::LinkingSwitch::new(true),
        tunnel: None,
        relay,
    };
    state = state.with_areas(area.routes());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, http::router(state)).await });
    address
}

pub(super) fn blocking<T>(work: impl FnOnce() -> T) -> T {
    tokio::task::block_in_place(work)
}

fn invitation(status: &Value) -> Value {
    status["invitationId"].clone()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn owner_route_create_orders_code_after_commit() {
    let fixture = Fixture::new().await;
    let address = serve(&fixture, true).await;
    let token = fixture.owner_token.clone();
    let created =
        blocking(|| ProductClient::connect(address, &token).ok("pairings.create", json!({})));
    let code = created["code"].as_str().unwrap();
    assert!(ManualCode::parse(code.as_bytes()).is_ok(), "{code}");
    let status = &created["status"];
    assert_eq!(status["phase"], "available");
    assert_eq!(status["cleanupPending"], false);
    assert!(status.get("claimedDeviceKey").is_none());
    assert!(status.get("terminal").is_none());
    let id: [u8; 16] = serde_json::from_value(invitation(status)).unwrap();
    let record = fixture.devices.read_pairing(InvitationId::new(id)).unwrap();
    assert_eq!(record.phase(), PairingPhase::Available);
    assert_eq!(status["expiresAtMs"], record.expires_at_ms());
    assert_eq!(status["createdAtMs"], record.created_at_ms());
    assert_eq!(status["generation"], record.intent().generation());
    assert_eq!(
        status["consentId"],
        json!(record.intent().id().bytes().to_vec())
    );
    assert_eq!(
        status["grant"],
        json!({"action": "sessions.history", "resource": {"organizationId": "org", "id": "gateway"}})
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn owner_route_creates_a_peer_gateway_invitation() {
    let fixture = Fixture::new().await;
    let address = serve(&fixture, true).await;
    let token = fixture.owner_token.clone();
    let (peer, device) = blocking(|| {
        let mut owner = ProductClient::connect(address, &token);
        let peer = owner.ok("pairings.create", json!({"enrollee": "gateway"}));
        let id = invitation(&peer["status"]);
        owner.ok("pairings.cancel", json!({"invitationId": id}));
        let device = owner.ok("pairings.create", json!({"enrollee": "device"}));
        (peer, device)
    });
    assert_eq!(peer["status"]["class"], "peer-gateway-conversation-read");
    assert_eq!(device["status"]["class"], "gateway-conversation-read");
    for created in [&peer, &device] {
        assert_eq!(
            created["status"]["grant"],
            json!({"action": "sessions.history", "resource": {"organizationId": "org", "id": "gateway"}})
        );
    }
    let id: [u8; 16] = serde_json::from_value(invitation(&peer["status"])).unwrap();
    assert_eq!(
        fixture
            .devices
            .read_pairing(InvitationId::new(id))
            .unwrap()
            .intent()
            .class(),
        ConsentClass::PeerRead
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn owner_route_lost_create_answer_keeps_slot() {
    let fixture = Fixture::new().await;
    let address = serve(&fixture, true).await;
    let token = fixture.owner_token.clone();
    blocking(|| {
        let mut owner = ProductClient::connect(address, &token);
        let first = owner.ok("pairings.create", json!({}));
        assert_eq!(
            owner.refused("pairings.create", json!({})),
            "pairing_slot_occupied"
        );
        let pending = owner.ok("pairings.list", json!({}));
        let items = pending["items"].as_array().unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["invitationId"], invitation(&first["status"]));
        assert!(
            !pending
                .to_string()
                .contains(first["code"].as_str().unwrap()),
            "pending never carries a code"
        );
        let cancelled = owner.ok(
            "pairings.cancel",
            json!({"invitationId": invitation(&first["status"])}),
        );
        assert_eq!(cancelled["phase"], "terminal");
        assert_eq!(cancelled["terminal"]["cause"], "cancelled");
        assert_eq!(
            cancelled["terminal"]["initiator"],
            json!({"kind": "principal", "principalId": "owner"})
        );
        let second = owner.ok("pairings.create", json!({}));
        assert_ne!(invitation(&second["status"]), invitation(&first["status"]));
        let pending = owner.ok("pairings.list", json!({}));
        assert_eq!(
            pending["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(invitation)
                .collect::<Vec<_>>(),
            vec![invitation(&second["status"])]
        );
        let status = owner.ok(
            "pairings.get",
            json!({"invitationId": invitation(&first["status"])}),
        );
        assert_eq!(status["terminal"]["cause"], "cancelled");
    });
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn owner_route_refuses_a_member_before_disclosure() {
    let fixture = Fixture::new().await;
    let IssueCredentialOutcome::Issued { evidence, .. } = fixture
        .registry
        .issue_sync(IssueCredentialRequest {
            purpose: CredentialIssuePurpose::Product,
            request_id: "member-request".into(),
            issuer_principal_id: "owner".into(),
            credential_id: "member-credential".into(),
            principal: PrincipalInputDto {
                id: "member-principal".into(),
                kind: PrincipalKindDto::Human,
                display_name: Some("Ada".to_owned()),
            },
            membership: MembershipInputDto {
                id: "member-membership".into(),
                principal_id: "member-principal".into(),
                organization_id: "org".into(),
                role: MembershipRoleDto::Member,
                state: MembershipStateDto::Active,
            },
            audience_id: "gateway".into(),
            issued_at: 100,
            expires_at: None,
            grants: vec![CredentialGrantDto {
                action: "sessions.history".into(),
                resource: ResourceDto {
                    organization_id: "org".into(),
                    id: "gateway".into(),
                },
            }],
        })
        .unwrap()
    else {
        panic!("a new member credential is issued");
    };
    let member = String::from_utf8(evidence.expose_bytes().to_vec()).unwrap();
    let linking = Linking::answering(Ok(LinkingApply::Restarting));
    let address = serve_with(&fixture, true, Some(linking.clone())).await;
    let token = fixture.owner_token.clone();
    let owned =
        blocking(|| ProductClient::connect(address, &token).ok("pairings.create", json!({})));
    let id = invitation(&owned["status"]);
    let before = fixture.devices.pending_pairings().unwrap();
    blocking(|| {
        let mut client = ProductClient::connect(address, &member);
        for (method, params) in [
            ("pairings.create", json!({})),
            ("pairings.create", json!({"enrollee": "gateway"})),
            ("pairings.create", json!({"enrollee": "environment"})),
            ("pairings.list", json!({})),
            ("pairings.get", json!({"invitationId": id})),
            ("pairings.cancel", json!({"invitationId": id})),
            ("pairings.deny", json!({"invitationId": id})),
            (
                "pairings.approve",
                json!({"invitationId": id, "deviceKey": vec![7; 32]}),
            ),
            ("pairings.setLinking", json!({"enabled": false})),
            ("pairings.setTunnel", json!({"enabled": true})),
            ("pairings.getTunnel", json!({})),
        ] {
            assert_eq!(client.refused(method, params), "not_allowed", "{method}");
        }
    });
    assert_eq!(fixture.devices.pending_pairings().unwrap(), before);
    assert!(linking.asked().is_empty(), "Cedar refused before the port");
    assert!(linking.tunnels.lock().unwrap().is_empty());
    let missing = blocking(|| {
        ProductClient::connect(address, &token)
            .refused("pairings.get", json!({"invitationId": vec![9; 16]}))
    });
    assert_eq!(missing, "pairing_not_found");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn owner_route_approve_exact_claim_before_effect() {
    let fixture = Fixture::new().await;
    let address = serve(&fixture, true).await;
    let (native, stop, listener, _) = fixture.listener().await;
    let token = fixture.owner_token.clone();
    for deny in [false, true] {
        let created =
            blocking(|| ProductClient::connect(address, &token).ok("pairings.create", json!({})));
        let id = invitation(&created["status"]);
        let (_, store) = pending(
            fixture.directory.path(),
            if deny {
                "client-deny"
            } else {
                "client-approve"
            },
        );
        let client = NativeEnrollmentClient::new(store, RuntimeDependencies::default().clock);
        let code = ManualCode::parse(created["code"].as_str().unwrap().as_bytes()).unwrap();
        let claimed = tokio::time::timeout(
            WAIT,
            client.enroll(TcpStream::connect(native).unwrap(), code, OsEntropy),
        )
        .await
        .unwrap()
        .unwrap();
        assert!(matches!(claimed, NativePairingStatus::Claimed(_)));
        blocking(|| {
            let mut owner = ProductClient::connect(address, &token);
            let status = owner.ok("pairings.get", json!({"invitationId": id}));
            assert_eq!(status["phase"], "claimed");
            let key: Vec<u8> = serde_json::from_value(status["claimedDeviceKey"].clone()).unwrap();
            if deny {
                let denied = owner.ok("pairings.deny", json!({"invitationId": id}));
                assert_eq!(denied["phase"], "terminal");
                assert_eq!(denied["terminal"]["cause"], "denied");
                assert_eq!(
                    denied["terminal"]["initiator"],
                    json!({"kind": "principal", "principalId": "owner"})
                );
                return;
            }
            let mut other = key.clone();
            other[0] ^= 1;
            assert_eq!(
                owner.refused(
                    "pairings.approve",
                    json!({"invitationId": id, "deviceKey": other})
                ),
                "pairing_conflict"
            );
            assert_eq!(
                owner.ok("pairings.get", json!({"invitationId": id}))["phase"],
                "claimed",
                "a conflicting approval changes nothing"
            );
            let approved = owner.ok(
                "pairings.approve",
                json!({"invitationId": id, "deviceKey": key}),
            );
            assert!(approved.get("activationStopped").is_none(), "{approved}");
            let approved = approved["status"].clone();
            assert_eq!(approved["phase"], "active");
            assert_eq!(approved["claimedDeviceKey"], json!(key));
            assert!(approved["credentialId"].is_string());
            assert!(approved["receiver"]["receiverId"].is_string());
            assert_eq!(approved["receiver"]["accessEpoch"], 1);
            assert_eq!(approved["cleanupPending"], false);
        });
        client.shutdown().await;
    }
    stop.send(()).unwrap();
    listener.await.unwrap().unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn owner_route_hides_another_owners_invitation() {
    let fixture = Fixture::new().await;
    let IssueCredentialOutcome::Issued { evidence, .. } = fixture
        .registry
        .provision_surface(
            "second-owner",
            "second-owner-request".into(),
            "second-owner-credential".into(),
            vec![
                "machines.manage".into(),
                "sessions.history".into(),
                "artifacts.read".into(),
            ],
            100,
            None,
        )
        .unwrap()
    else {
        panic!("a new admin surface credential is issued");
    };
    let second = String::from_utf8(evidence.expose_bytes().to_vec()).unwrap();
    let address = serve(&fixture, true).await;
    let token = fixture.owner_token.clone();
    let owned =
        blocking(|| ProductClient::connect(address, &token).ok("pairings.create", json!({})));
    let id = invitation(&owned["status"]);
    let before = fixture.devices.pending_pairings().unwrap();
    blocking(|| {
        let mut other = ProductClient::connect(address, &second);
        for (method, params) in [
            ("pairings.get", json!({"invitationId": id})),
            ("pairings.cancel", json!({"invitationId": id})),
            ("pairings.deny", json!({"invitationId": id})),
            (
                "pairings.approve",
                json!({"invitationId": id, "deviceKey": vec![7; 32]}),
            ),
        ] {
            assert_eq!(
                other.refused(method, params.clone()),
                other.refused(method, {
                    let mut unknown = params;
                    unknown["invitationId"] = json!(vec![9; 16]);
                    unknown
                }),
                "{method}: another owner's invitation must read as unknown"
            );
        }
        assert_eq!(
            other.refused("pairings.get", json!({"invitationId": id})),
            "pairing_not_found"
        );
        assert_eq!(other.ok("pairings.list", json!({}))["items"], json!([]));
    });
    assert_eq!(fixture.devices.pending_pairings().unwrap(), before);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn owner_route_without_the_consent_grant_is_forbidden() {
    let fixture = Fixture::with_read(false).await;
    let address = serve(&fixture, true).await;
    let token = fixture.owner_token.clone();
    blocking(|| {
        let mut owner = ProductClient::connect(address, &token);
        for params in [json!({}), json!({"enrollee": "gateway"})] {
            assert_eq!(owner.refused("pairings.create", params), "not_allowed");
        }
        assert_eq!(owner.ok("pairings.list", json!({}))["items"], json!([]));
    });
    assert!(fixture.devices.pending_pairings().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn owner_route_refuses_malformed_params_before_the_store() {
    let fixture = Fixture::new().await;
    let address = serve(&fixture, true).await;
    let token = fixture.owner_token.clone();
    blocking(|| {
        let mut owner = ProductClient::connect(address, &token);
        for (method, params) in [
            ("pairings.create", json!({"code": "ABCD-2345"})),
            ("pairings.create", json!({"enrollee": "admin"})),
            ("pairings.create", json!({"enrollee": "environment"})),
            (
                "pairings.create",
                json!({"enrollee": "gateway", "grant": "sessions.change"}),
            ),
            ("pairings.list", json!({"all": true})),
            ("pairings.get", json!({"invitationId": vec![1; 15]})),
            ("pairings.get", json!({"invitationId": vec![1; 17]})),
            ("pairings.get", json!({"invitationId": vec![256; 16]})),
            ("pairings.get", json!({})),
            (
                "pairings.cancel",
                json!({"invitationId": vec![1; 16], "reason": "x"}),
            ),
            (
                "pairings.approve",
                json!({"invitationId": vec![1; 16], "deviceKey": vec![1; 31]}),
            ),
            ("pairings.approve", json!({"invitationId": vec![1; 16]})),
            ("pairings.setLinking", json!({})),
            ("pairings.setLinking", json!({"enabled": "yes"})),
            (
                "pairings.setLinking",
                json!({"enabled": true, "requestId": "r"}),
            ),
        ] {
            assert_eq!(
                owner.refused(method, params.clone()),
                "invalid_request",
                "{method} {params}"
            );
        }
    });
    assert!(fixture.devices.pending_pairings().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn owner_route_without_native_pairing_is_not_configured() {
    let fixture = Fixture::new().await;
    let address = serve(&fixture, false).await;
    let token = fixture.owner_token.clone();
    blocking(|| {
        let mut owner = ProductClient::connect(address, &token);
        for (method, params) in [
            ("pairings.create", json!({})),
            ("pairings.list", json!({})),
            ("pairings.get", json!({"invitationId": vec![1; 16]})),
            ("pairings.cancel", json!({"invitationId": vec![1; 16]})),
        ] {
            assert_eq!(owner.refused(method, params), "not_supported");
        }
    });
    assert!(fixture.devices.pending_pairings().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn set_linking_is_answered_while_pairing_is_off() {
    let fixture = Fixture::new().await;
    let token = fixture.owner_token.clone();
    let linking = Linking::answering(Ok(LinkingApply::Restarting));
    let address = serve_with(&fixture, false, Some(linking.clone())).await;
    let answer = blocking(|| {
        ProductClient::connect(address, &token).ok("pairings.setLinking", json!({"enabled": true}))
    });
    assert_eq!(answer, json!({"enabled": true, "applies": "restarting"}));
    let asked = linking.asked();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].0.principal_id, "owner");
    assert!(asked[0].1);
    for (error, code) in [
        (LinkingError::Busy, "busy"),
        (LinkingError::AddressInUse, "pairing_address_in_use"),
        (LinkingError::Unavailable, "unavailable"),
        (LinkingError::AuditUnavailable, "audit_unavailable"),
    ] {
        let address = serve_with(&fixture, false, Some(Linking::answering(Err(error)))).await;
        let refused = blocking(|| {
            ProductClient::connect(address, &token)
                .refused("pairings.setLinking", json!({"enabled": false}))
        });
        assert_eq!(refused, code);
    }
    let address = serve(&fixture, true).await;
    let refused = blocking(|| {
        ProductClient::connect(address, &token)
            .refused("pairings.setLinking", json!({"enabled": true}))
    });
    assert_eq!(refused, "unavailable");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn owner_route_reports_activation_stops_on_the_wire() {
    for retryable in [true, false] {
        let (fixture, receivers) = crate::activation::fixture().await;
        let address = serve(&fixture, true).await;
        let (native, stop, listener, _) = fixture.listener().await;
        let token = fixture.owner_token.clone();
        let created =
            blocking(|| ProductClient::connect(address, &token).ok("pairings.create", json!({})));
        let id = invitation(&created["status"]);
        let (_, store) = pending(fixture.directory.path(), "client");
        let client = NativeEnrollmentClient::new(store, RuntimeDependencies::default().clock);
        let code = ManualCode::parse(created["code"].as_str().unwrap().as_bytes()).unwrap();
        tokio::time::timeout(
            WAIT,
            client.enroll(TcpStream::connect(native).unwrap(), code, OsEntropy),
        )
        .await
        .unwrap()
        .unwrap();
        if retryable {
            receivers.lose_pair_answer.store(true, Ordering::SeqCst);
        } else {
            receivers.revoke_after_pair.store(true, Ordering::SeqCst);
        }
        blocking(|| {
            let mut owner = ProductClient::connect(address, &token);
            let key =
                owner.ok("pairings.get", json!({"invitationId": id}))["claimedDeviceKey"].clone();
            let approve = json!({"invitationId": id, "deviceKey": key});
            let stopped = owner.ok("pairings.approve", approve.clone());
            assert_eq!(stopped["status"]["phase"], "staging", "{stopped}");
            assert_eq!(
                stopped["activationStopped"],
                if retryable { "retryable" } else { "permanent" }
            );
            let again = owner.ok("pairings.approve", approve);
            if retryable {
                assert_eq!(again["status"]["phase"], "active", "{again}");
                assert!(again.get("activationStopped").is_none());
            } else {
                assert_eq!(again["activationStopped"], "permanent", "{again}");
            }
        });
        client.shutdown().await;
        stop.send(()).unwrap();
        listener.await.unwrap().unwrap();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pairing_cancel_records_the_inventory_and_a_failure_still_cancels() {
    let fixture = Fixture::new().await;
    let asked = Arc::new(AtomicBool::new(false));
    fixture.gateway.bind_fence_capture(Arc::new(FlagCapture {
        asked: asked.clone(),
    }));
    let address = serve(&fixture, true).await;
    let token = fixture.owner_token.clone();
    blocking(|| {
        let mut owner = ProductClient::connect(address, &token);
        let created = owner.ok("pairings.create", json!({}));
        let id = invitation(&created["status"]);
        let cancelled = owner.ok("pairings.cancel", json!({"invitationId": id}));
        assert_eq!(cancelled["phase"], "terminal", "{cancelled}");
        assert_eq!(cancelled["terminal"]["cause"], "cancelled", "{cancelled}");
    });
    assert!(asked.load(Ordering::SeqCst));
    asked.store(false, Ordering::SeqCst);
    blocking(|| {
        let mut owner = ProductClient::connect(address, &token);
        let created = owner.ok("pairings.create", json!({}));
        let id = invitation(&created["status"]);
        let denied = owner.ok("pairings.deny", json!({"invitationId": id}));
        assert_eq!(denied["phase"], "terminal", "{denied}");
        assert_eq!(denied["terminal"]["cause"], "denied", "{denied}");
    });
    assert!(!asked.load(Ordering::SeqCst));
}

struct FlagCapture {
    asked: Arc<AtomicBool>,
}

#[async_trait::async_trait]
impl FenceCapture for FlagCapture {
    async fn capture(&self) -> Result<(), FenceCaptureError> {
        self.asked.store(true, Ordering::SeqCst);
        Err(FenceCaptureError::NotStored)
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn set_tunnel_reaches_the_port_checked_and_the_saved_tunnel_reads_without_its_token() {
    let fixture = Fixture::new().await;
    let token = fixture.owner_token.clone();
    let linking = Linking::answering(Ok(LinkingApply::Restarting));
    let address = serve_with(&fixture, false, Some(linking.clone())).await;
    let (answer, saved) = blocking(|| {
        let mut owner = ProductClient::connect(address, &token);
        let answer = owner.ok(
            "pairings.setTunnel",
            json!({
                "enabled": true,
                "mode": "named",
                "hostname": "https://g.example.com",
                "token": "eyJ0b2tlbiI6MX0"
            }),
        );
        for params in [
            json!({"enabled": true, "hostname": "http://g.example.com"}),
            json!({"enabled": true, "hostname": "https://g.example.com/path"}),
            json!({"enabled": true, "token": "has space"}),
            json!({"enabled": true, "mode": "mesh"}),
            json!({"enabled": "yes"}),
        ] {
            assert_eq!(
                owner.refused("pairings.setTunnel", params.clone()),
                "invalid_request",
                "{params}"
            );
        }
        let saved = owner.ok("pairings.getTunnel", json!({}));
        (answer, saved)
    });
    assert_eq!(
        answer,
        json!({"enabled": true, "mode": "named", "applies": "restarting"})
    );
    let asked = linking.tunnels.lock().unwrap().clone();
    assert_eq!(asked.len(), 1, "refused requests never reached the port");
    assert_eq!(asked[0].token.as_ref().unwrap().expose(), "eyJ0b2tlbiI6MX0");
    assert_eq!(
        saved,
        json!({
            "enabled": true,
            "mode": "named",
            "hostname": "https://g.example.com",
            "hasToken": true,
            "ingress": "127.0.0.1:47651",
            "status": "off"
        })
    );
    for (error, code) in [
        (LinkingError::Busy, "busy"),
        (LinkingError::LinkingOff, "pairing_linking_off"),
        (LinkingError::TunnelIncomplete, "pairing_tunnel_incomplete"),
        (LinkingError::AddressInUse, "pairing_address_in_use"),
    ] {
        let address = serve_with(&fixture, false, Some(Linking::answering(Err(error)))).await;
        let refused = blocking(|| {
            ProductClient::connect(address, &token)
                .refused("pairings.setTunnel", json!({"enabled": true}))
        });
        assert_eq!(refused, code);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tunnel_names_the_served_relay_and_omits_it_when_none() {
    let fixture = Fixture::new().await;
    let token = fixture.owner_token.clone();
    for (relay, named) in [
        (
            Some(RelayAddress::try_from(DEFAULT_NATIVE_RELAY.to_owned()).unwrap()),
            Some(DEFAULT_NATIVE_RELAY),
        ),
        (
            Some(RelayAddress::try_from("relay.example:7444".to_owned()).unwrap()),
            Some("relay.example:7444"),
        ),
        (None, None),
    ] {
        let linking = Linking::answering(Ok(LinkingApply::Unchanged));
        let address = serve_relaying(&fixture, false, Some(linking), relay).await;
        let tunnel = blocking(|| {
            ProductClient::connect(address, &token).ok("pairings.getTunnel", json!({}))
        });
        assert_eq!(
            tunnel.get("relay").cloned(),
            named.map(Value::from),
            "{tunnel}"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn same_person_choice_requires_an_authoritative_human_not_an_admin_surface() {
    let fixture = Fixture::new().await;
    let IssueCredentialOutcome::Issued { evidence, .. } = fixture
        .registry
        .provision_surface(
            "pairing-admin",
            "pairing-admin-request".into(),
            "pairing-admin-credential".into(),
            vec![
                "machines.manage".into(),
                "sessions.history".into(),
                "artifacts.read".into(),
            ],
            100,
            None,
        )
        .unwrap()
    else {
        panic!("a fresh admin surface is issued")
    };
    assert_eq!(
        fixture
            .registry
            .principal_kind("surface:pairing-admin")
            .unwrap(),
        Some(nessa_auth::domain::PrincipalKind::Integration)
    );
    let token = String::from_utf8(evidence.expose_bytes().to_vec()).unwrap();
    let address = serve(&fixture, true).await;
    blocking(|| {
        let mut surface = ProductClient::connect(address, &token);
        let plain = surface.ok("pairings.create", json!({"enrollee":"gateway"}));
        assert_eq!(plain["status"]["samePerson"], false);
        let id = invitation(&plain["status"]);
        assert!(!fixture
            .devices
            .read_pairing(InvitationId::new(
                serde_json::from_value(id.clone()).unwrap()
            ))
            .unwrap()
            .intent()
            .same_person());
        let ended = surface.ok("pairings.cancel", json!({"invitationId":id}));
        assert_eq!(ended["samePerson"], false);
    });
    let before = fixture.devices.pending_pairings().unwrap();
    let revision = fixture.registry.identity().unwrap().revision;
    blocking(|| {
        let mut surface = ProductClient::connect(address, &token);
        assert_eq!(
            surface.refused(
                "pairings.create",
                json!({"enrollee":"gateway","samePerson":true})
            ),
            "pairing_ineligible"
        );
    });
    assert_eq!(fixture.devices.pending_pairings().unwrap(), before);
    assert_eq!(fixture.registry.identity().unwrap().revision, revision);
    blocking(|| {
        use std::io::Write as _;

        let credential = fixture.directory.path().join("owner-cli.token");
        nessa_local_storage::open(&credential, nessa_local_storage::OpenMode::CreateNew)
            .unwrap()
            .write_all(fixture.owner_token.as_bytes())
            .unwrap();
        let mut cli =
            nessa_server::cli::infrastructure::LocalGateway::connect(address, &credential).unwrap();
        let human = nessa_server::cli::application::invoke(
            &mut cli,
            "pairings.create",
            json!({"enrollee":"gateway","samePerson":true}),
        )
        .unwrap();
        assert_eq!(human["status"]["samePerson"], true);
        let id = invitation(&human["status"]);
        let read = nessa_server::cli::application::invoke(
            &mut cli,
            "pairings.get",
            json!({"invitationId":id}),
        )
        .unwrap();
        assert_eq!(read["samePerson"], true);
        let pending =
            nessa_server::cli::application::invoke(&mut cli, "pairings.list", json!({})).unwrap();
        assert_eq!(pending["items"][0]["samePerson"], true);
        let record = fixture
            .devices
            .read_pairing(InvitationId::new(
                serde_json::from_value(invitation(&human["status"])).unwrap(),
            ))
            .unwrap();
        assert!(record.intent().same_person());
        assert_eq!(
            fixture
                .registry
                .principal_kind(record.intent().owner().as_str())
                .unwrap(),
            Some(nessa_auth::domain::PrincipalKind::Human)
        );
        let ended = nessa_server::cli::application::invoke(
            &mut cli,
            "pairings.cancel",
            json!({"invitationId":id}),
        )
        .unwrap();
        assert_eq!(ended["samePerson"], true);
    });
    fixture.gateway.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn non_peer_owner_status_does_not_advertise_a_gateway_choice() {
    for (enrollee, fixture) in [
        ("device", Fixture::new().await),
        ("ownerPhone", Fixture::phone_owner().await),
    ] {
        let address = serve(&fixture, true).await;
        blocking(|| {
            let mut owner = ProductClient::connect(address, &fixture.owner_token);
            let created = owner.ok("pairings.create", json!({"enrollee":enrollee}));
            assert!(created["status"].get("samePerson").is_none());
            let id = invitation(&created["status"]);
            let read = owner.ok("pairings.get", json!({"invitationId":id}));
            assert!(read.get("samePerson").is_none());
            let pending = owner.ok("pairings.list", json!({}));
            assert!(pending["items"][0].get("samePerson").is_none());
            let ended = owner.ok("pairings.cancel", json!({"invitationId":id}));
            assert!(ended.get("samePerson").is_none());
        });
        fixture.gateway.shutdown().await;
    }
}
