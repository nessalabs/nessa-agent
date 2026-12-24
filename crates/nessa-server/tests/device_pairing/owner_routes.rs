//! Owner pairing methods over the real `/session` route, registry, Cedar and
//! native enrollment runtime. Design rows O1–O4, W1 and S1 in
//! `docs/design/auth/device-pairing.md` ("Owner routes and mounting").
use super::product_client::ProductClient;
use super::support::{pending, Fixture, Time, WAIT};
use nessa_auth::domain::pairing::ConsentClass;
use nessa_auth::{
    adapters::{
        cedar::CedarPolicyEvaluator,
        pairing::{ManualCode, OsEntropy},
    },
    application::{
        credential_admin::{
            CredentialIssuePurpose, IssueCredentialOutcome, IssueCredentialRequest,
        },
        dto::{
            CredentialGrantDto, MembershipInputDto, MembershipRoleDto, MembershipStateDto,
            PrincipalInputDto, PrincipalKindDto, ResourceDto,
        },
        pairing::PairingStore,
    },
    domain::{
        pairing::{InvitationId, PairingPhase},
        AudienceId, OrganizationId, ResourceId,
    },
};
use nessa_client_core::pairing::NativeEnrollmentClient;
use nessa_device_pairing::tunnel::application::TunnelMode;
use nessa_device_pairing::{
    application::{
        LinkingApply, LinkingCaller, LinkingChange, LinkingError, NativeLinking, SavedTunnel,
        TunnelChange, TunnelRequest,
    },
    infrastructure::{InvitationEntropy, PairingOwnerCommands},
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
use nessa_types::agents::AgentId;
use serde_json::{json, Value};
use std::{
    net::{SocketAddr, TcpStream},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

/// What `pairing.setLinking` and `pairing.setTunnel` asked, answering
/// `answer` to each.
struct Linking {
    asked: std::sync::Mutex<Vec<(LinkingCaller, bool)>>,
    tunnels: std::sync::Mutex<Vec<TunnelRequest>>,
    answer: Result<LinkingApply, LinkingError>,
}

impl Linking {
    fn answering(answer: Result<LinkingApply, LinkingError>) -> Arc<Self> {
        Arc::new(Self {
            asked: std::sync::Mutex::new(Vec::new()),
            tunnels: std::sync::Mutex::new(Vec::new()),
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
}

/// Serve the real product route for `fixture`'s gateway, with or without its
/// owner pairing commands.
pub(super) async fn serve(fixture: &Fixture, pairing: bool) -> SocketAddr {
    serve_with(fixture, pairing, None).await
}

/// [`serve`], with `linking` behind `pairing.setLinking`.
async fn serve_with(fixture: &Fixture, pairing: bool, linking: Option<Arc<Linking>>) -> SocketAddr {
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
            owner_phone_purpose: fixture.registry.clone(),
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
    );
    if pairing {
        state = state.with_pairing(Arc::new(PairingOwnerCommands::new(
            fixture.gateway.clone(),
            Arc::new(|| Box::new(OsEntropy) as Box<dyn InvitationEntropy>),
        )));
    }
    let pairing = state.linking.commands.clone();
    let area = nessa_gateway_machines::DeviceLinkingArea {
        gateway: state.gateway.clone(),
        pairing: pairing.map(|commands| commands as Arc<dyn nessa_gateway_machines::OwnersPairing>),
        linking: linking.map(|linking| linking as Arc<dyn NativeLinking>),
        tunnel: None,
        relay,
    };
    state = state.with_areas(area.routes());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, http::router(state)).await });
    address
}

/// Run blocking client work without stalling the runtime serving it.
pub(super) fn blocking<T>(work: impl FnOnce() -> T) -> T {
    tokio::task::block_in_place(work)
}

fn invitation(status: &Value) -> Value {
    status["invitationId"].clone()
}

/// Row O1: the code is answered only from the committed record.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn owner_route_create_orders_code_after_commit() {
    let fixture = Fixture::new().await;
    let address = serve(&fixture, true).await;
    let token = fixture.owner_token.clone();
    let created =
        blocking(|| ProductClient::connect(address, &token).ok("pairing.create", json!({})));
    let code = created["code"].as_str().unwrap();
    assert!(ManualCode::parse(code.as_bytes()).is_ok(), "{code}");
    let status = &created["status"];
    assert_eq!(status["phase"], "available");
    assert_eq!(status["cleanupPending"], false);
    assert!(status.get("claimedDeviceKey").is_none());
    assert!(status.get("terminal").is_none());
    let id: [u8; 16] = serde_json::from_value(invitation(status)).unwrap();
    let record = fixture
        .registry
        .read_pairing(InvitationId::new(id))
        .unwrap();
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

/// Row H1 (`docs/design/auth/peer-gateways.md`): the owner chooses who an
/// invitation enrolls. `enrollee: "gateway"` creates a peer gateway's
/// invitation on the same method and listener; its status names the peer class
/// and the same read grant. Absent or `"device"` is a device's.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn owner_route_creates_a_peer_gateway_invitation() {
    let fixture = Fixture::new().await;
    let address = serve(&fixture, true).await;
    let token = fixture.owner_token.clone();
    let (peer, device) = blocking(|| {
        let mut owner = ProductClient::connect(address, &token);
        let peer = owner.ok("pairing.create", json!({"enrollee": "gateway"}));
        let id = invitation(&peer["status"]);
        owner.ok("pairing.cancel", json!({"invitationId": id}));
        let device = owner.ok("pairing.create", json!({"enrollee": "device"}));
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
            .registry
            .read_pairing(InvitationId::new(id))
            .unwrap()
            .intent()
            .class(),
        ConsentClass::PeerRead
    );
}

/// Every gateway runs only its own agents (ADR 1417): no gateway is paired
/// to serve as another's environment, so that invitation is refused as
/// malformed and nothing is created.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn owner_route_refuses_an_environment_invitation() {
    let fixture = Fixture::new().await;
    let address = serve(&fixture, true).await;
    let token = fixture.owner_token.clone();
    blocking(|| {
        let mut owner = ProductClient::connect(address, &token);
        assert_eq!(
            owner.refused("pairing.create", json!({"enrollee": "environment"})),
            "invalid_request"
        );
    });
    assert!(fixture.registry.pending_pairings().unwrap().is_empty());
}

/// Row O2: a lost create answer keeps its slot; pending finds it without its
/// code, cancel ends it as the owner's, and a new create then succeeds.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn owner_route_lost_create_answer_keeps_slot() {
    let fixture = Fixture::new().await;
    let address = serve(&fixture, true).await;
    let token = fixture.owner_token.clone();
    blocking(|| {
        let mut owner = ProductClient::connect(address, &token);
        let first = owner.ok("pairing.create", json!({}));
        assert_eq!(
            owner.refused("pairing.create", json!({})),
            "pairing_slot_occupied"
        );
        let pending = owner.ok("pairing.pending", json!({}));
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
            "pairing.cancel",
            json!({"invitationId": invitation(&first["status"])}),
        );
        assert_eq!(cancelled["phase"], "terminal");
        assert_eq!(cancelled["terminal"]["cause"], "cancelled");
        assert_eq!(
            cancelled["terminal"]["initiator"],
            json!({"kind": "principal", "principalId": "owner"})
        );
        let second = owner.ok("pairing.create", json!({}));
        assert_ne!(invitation(&second["status"]), invitation(&first["status"]));
        // An ended invitation is not pending; the new one is.
        let pending = owner.ok("pairing.pending", json!({}));
        assert_eq!(
            pending["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(invitation)
                .collect::<Vec<_>>(),
            vec![invitation(&second["status"])]
        );
        // Status of the cancelled one still reads its first cause.
        let status = owner.ok(
            "pairing.status",
            json!({"invitationId": invitation(&first["status"])}),
        );
        assert_eq!(status["terminal"]["cause"], "cancelled");
    });
}

/// Row O3: a member session is refused at socket admission, before any
/// registry read, and creates nothing; an unknown invitation is not found.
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
        blocking(|| ProductClient::connect(address, &token).ok("pairing.create", json!({})));
    let id = invitation(&owned["status"]);
    let before = fixture.registry.pending_pairings().unwrap();
    blocking(|| {
        let mut client = ProductClient::connect(address, &member);
        for (method, params) in [
            ("pairing.create", json!({})),
            ("pairing.create", json!({"enrollee": "gateway"})),
            ("pairing.create", json!({"enrollee": "environment"})),
            ("pairing.pending", json!({})),
            ("pairing.status", json!({"invitationId": id})),
            ("pairing.cancel", json!({"invitationId": id})),
            ("pairing.deny", json!({"invitationId": id})),
            (
                "pairing.approve",
                json!({"invitationId": id, "deviceKey": vec![7; 32]}),
            ),
            ("pairing.setLinking", json!({"enabled": false})),
            ("pairing.setTunnel", json!({"enabled": true})),
            ("pairing.tunnel", json!({})),
        ] {
            assert_eq!(client.refused(method, params), "forbidden", "{method}");
        }
    });
    assert_eq!(fixture.registry.pending_pairings().unwrap(), before);
    assert!(linking.asked().is_empty(), "Cedar refused before the port");
    assert!(linking.tunnels.lock().unwrap().is_empty());
    let missing = blocking(|| {
        ProductClient::connect(address, &token)
            .refused("pairing.status", json!({"invitationId": vec![9; 16]}))
    });
    assert_eq!(missing, "pairing_not_found");
}

/// Row O4: approval names the exact claimed key; another key is a conflict
/// that changes nothing, and the claimed key is carried through to Active
/// (slice 2b). Deny of a claimed enrollment ends it as the owner's.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn owner_route_approve_exact_claim_before_effect() {
    let fixture = Fixture::new().await;
    let address = serve(&fixture, true).await;
    let (native, stop, listener, _) = fixture.listener().await;
    let token = fixture.owner_token.clone();
    for deny in [false, true] {
        let created =
            blocking(|| ProductClient::connect(address, &token).ok("pairing.create", json!({})));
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
            let status = owner.ok("pairing.status", json!({"invitationId": id}));
            assert_eq!(status["phase"], "claimed");
            let key: Vec<u8> = serde_json::from_value(status["claimedDeviceKey"].clone()).unwrap();
            if deny {
                let denied = owner.ok("pairing.deny", json!({"invitationId": id}));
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
                    "pairing.approve",
                    json!({"invitationId": id, "deviceKey": other})
                ),
                "pairing_conflict"
            );
            assert_eq!(
                owner.ok("pairing.status", json!({"invitationId": id}))["phase"],
                "claimed",
                "a conflicting approval changes nothing"
            );
            let approved = owner.ok(
                "pairing.approve",
                json!({"invitationId": id, "deviceKey": key}),
            );
            assert!(approved.get("activationStopped").is_none(), "{approved}");
            let approved = approved["status"].clone();
            // Approval carries the exact key through to an issued credential
            // and its paired receiver (slice 2b, rows A1, A2).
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

/// Row O3: another administrator of the same organization cannot tell another
/// owner's invitation from an unknown one, and cannot change it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn owner_route_hides_another_owners_invitation() {
    let fixture = Fixture::new().await;
    // A second admin principal in the same organization, with the same grants.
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
        blocking(|| ProductClient::connect(address, &token).ok("pairing.create", json!({})));
    let id = invitation(&owned["status"]);
    let before = fixture.registry.pending_pairings().unwrap();
    blocking(|| {
        let mut other = ProductClient::connect(address, &second);
        for (method, params) in [
            ("pairing.status", json!({"invitationId": id})),
            ("pairing.cancel", json!({"invitationId": id})),
            ("pairing.deny", json!({"invitationId": id})),
            (
                "pairing.approve",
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
            other.refused("pairing.status", json!({"invitationId": id})),
            "pairing_not_found"
        );
        // Listing shows only the caller's own enrollments.
        assert_eq!(other.ok("pairing.pending", json!({}))["items"], json!([]));
    });
    assert_eq!(fixture.registry.pending_pairings().unwrap(), before);
}

/// Row O3: an administrator whose credential does not allow what the consent
/// grants (`conversation.read`) passes socket admission and is refused by
/// Auth's exact consent check, as `forbidden`, with nothing created.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn owner_route_without_the_consent_grant_is_forbidden() {
    let fixture = Fixture::with_read(false).await;
    let address = serve(&fixture, true).await;
    let token = fixture.owner_token.clone();
    blocking(|| {
        let mut owner = ProductClient::connect(address, &token);
        for params in [json!({}), json!({"enrollee": "gateway"})] {
            assert_eq!(owner.refused("pairing.create", params), "forbidden");
        }
        // Listing asks the same check per record; with none, nothing is shown.
        assert_eq!(owner.ok("pairing.pending", json!({}))["items"], json!([]));
    });
    assert!(fixture.registry.pending_pairings().unwrap().is_empty());
}

/// Row W1: malformed params are refused by the generated DTO before the
/// runtime is asked, and nothing is created.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn owner_route_refuses_malformed_params_before_the_store() {
    let fixture = Fixture::new().await;
    let address = serve(&fixture, true).await;
    let token = fixture.owner_token.clone();
    blocking(|| {
        let mut owner = ProductClient::connect(address, &token);
        for (method, params) in [
            ("pairing.create", json!({"code": "ABCD-2345"})),
            ("pairing.create", json!({"enrollee": "admin"})),
            (
                "pairing.create",
                json!({"enrollee": "gateway", "grant": "sessions.change"}),
            ),
            ("pairing.pending", json!({"all": true})),
            ("pairing.status", json!({"invitationId": vec![1; 15]})),
            ("pairing.status", json!({"invitationId": vec![1; 17]})),
            ("pairing.status", json!({"invitationId": vec![256; 16]})),
            ("pairing.status", json!({})),
            (
                "pairing.cancel",
                json!({"invitationId": vec![1; 16], "reason": "x"}),
            ),
            (
                "pairing.approve",
                json!({"invitationId": vec![1; 16], "deviceKey": vec![1; 31]}),
            ),
            ("pairing.approve", json!({"invitationId": vec![1; 16]})),
            ("pairing.setLinking", json!({})),
            ("pairing.setLinking", json!({"enabled": "yes"})),
            (
                "pairing.setLinking",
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
    assert!(fixture.registry.pending_pairings().unwrap().is_empty());
}

/// Row S1 (route side): without native pairing every pairing method answers
/// `pairing_not_configured`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn owner_route_without_native_pairing_is_not_configured() {
    let fixture = Fixture::new().await;
    let address = serve(&fixture, false).await;
    let token = fixture.owner_token.clone();
    blocking(|| {
        let mut owner = ProductClient::connect(address, &token);
        for (method, params) in [
            ("pairing.create", json!({})),
            ("pairing.pending", json!({})),
            ("pairing.status", json!({"invitationId": vec![1; 16]})),
            ("pairing.cancel", json!({"invitationId": vec![1; 16]})),
        ] {
            assert_eq!(owner.refused(method, params), "pairing_not_configured");
        }
    });
    assert!(fixture.registry.pending_pairings().unwrap().is_empty());
}

/// Row L23 (route side): `pairing.setLinking` is answered while native
/// pairing is off — turning it on is how it comes to run — with the caller
/// named to the port, and each refusal said as its own code. Without a port
/// it is unavailable.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn set_linking_is_answered_while_pairing_is_off() {
    let fixture = Fixture::new().await;
    let token = fixture.owner_token.clone();
    let linking = Linking::answering(Ok(LinkingApply::Restarting));
    let address = serve_with(&fixture, false, Some(linking.clone())).await;
    let answer = blocking(|| {
        ProductClient::connect(address, &token).ok("pairing.setLinking", json!({"enabled": true}))
    });
    assert_eq!(answer, json!({"enabled": true, "applies": "restarting"}));
    let asked = linking.asked();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].0.principal_id, "owner");
    assert!(asked[0].1);
    for (error, code) in [
        (LinkingError::Busy, "pairing_busy"),
        (LinkingError::AddressInUse, "pairing_address_in_use"),
        (LinkingError::Unavailable, "pairing_unavailable"),
        (LinkingError::AuditUnavailable, "pairing_audit_unavailable"),
    ] {
        let address = serve_with(&fixture, false, Some(Linking::answering(Err(error)))).await;
        let refused = blocking(|| {
            ProductClient::connect(address, &token)
                .refused("pairing.setLinking", json!({"enabled": false}))
        });
        assert_eq!(refused, code);
    }
    let address = serve(&fixture, true).await;
    let refused = blocking(|| {
        ProductClient::connect(address, &token)
            .refused("pairing.setLinking", json!({"enabled": true}))
    });
    assert_eq!(refused, "pairing_unavailable");
}

/// Row A11: approval's typed stop reaches the wire, `retryable` for a
/// receiver whose answer was lost (approving again then reaches active) and
/// `permanent` for a receiver no longer holding the pairing.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn owner_route_reports_activation_stops_on_the_wire() {
    for retryable in [true, false] {
        let (fixture, receivers) = crate::activation::fixture().await;
        let address = serve(&fixture, true).await;
        let (native, stop, listener, _) = fixture.listener().await;
        let token = fixture.owner_token.clone();
        let created =
            blocking(|| ProductClient::connect(address, &token).ok("pairing.create", json!({})));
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
                owner.ok("pairing.status", json!({"invitationId": id}))["claimedDeviceKey"].clone();
            let approve = json!({"invitationId": id, "deviceKey": key});
            let stopped = owner.ok("pairing.approve", approve.clone());
            assert_eq!(stopped["status"]["phase"], "staging", "{stopped}");
            assert_eq!(
                stopped["activationStopped"],
                if retryable { "retryable" } else { "permanent" }
            );
            let again = owner.ok("pairing.approve", approve);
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

/// A pairing cancellation commits a credential revocation inside Auth, which
/// does not call the credential admin. The inventory is asked after that
/// commit. A capture that fails leaves the cancellation. A denial does not
/// ask.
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
        let created = owner.ok("pairing.create", json!({}));
        let id = invitation(&created["status"]);
        let cancelled = owner.ok("pairing.cancel", json!({"invitationId": id}));
        assert_eq!(cancelled["phase"], "terminal", "{cancelled}");
        assert_eq!(cancelled["terminal"]["cause"], "cancelled", "{cancelled}");
    });
    assert!(asked.load(Ordering::SeqCst));
    asked.store(false, Ordering::SeqCst);
    blocking(|| {
        let mut owner = ProductClient::connect(address, &token);
        let created = owner.ok("pairing.create", json!({}));
        let id = invitation(&created["status"]);
        let denied = owner.ok("pairing.deny", json!({"invitationId": id}));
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

/// Tunnel rows T7 and T8 (route side): `pairing.setTunnel` reaches the port
/// with a checked request, a hostname or token that is not one is refused
/// before it, each refusal is its own code, and `pairing.tunnel` never
/// carries the token. With no tunnel running, it is off.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn set_tunnel_reaches_the_port_checked_and_the_saved_tunnel_reads_without_its_token() {
    let fixture = Fixture::new().await;
    let token = fixture.owner_token.clone();
    let linking = Linking::answering(Ok(LinkingApply::Restarting));
    let address = serve_with(&fixture, false, Some(linking.clone())).await;
    let (answer, saved) = blocking(|| {
        let mut owner = ProductClient::connect(address, &token);
        let answer = owner.ok(
            "pairing.setTunnel",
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
                owner.refused("pairing.setTunnel", params.clone()),
                "invalid_request",
                "{params}"
            );
        }
        let saved = owner.ok("pairing.tunnel", json!({}));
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
        (LinkingError::Busy, "pairing_busy"),
        (LinkingError::LinkingOff, "pairing_linking_off"),
        (LinkingError::TunnelIncomplete, "pairing_tunnel_incomplete"),
        (LinkingError::AddressInUse, "pairing_address_in_use"),
    ] {
        let address = serve_with(&fixture, false, Some(Linking::answering(Err(error)))).await;
        let refused = blocking(|| {
            ProductClient::connect(address, &token)
                .refused("pairing.setTunnel", json!({"enabled": true}))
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
        let tunnel =
            blocking(|| ProductClient::connect(address, &token).ok("pairing.tunnel", json!({})));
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
        let plain = surface.ok("pairing.create", json!({"enrollee":"gateway"}));
        assert_eq!(plain["status"]["samePerson"], false);
        let id = invitation(&plain["status"]);
        assert!(!fixture
            .registry
            .read_pairing(InvitationId::new(
                serde_json::from_value(id.clone()).unwrap()
            ))
            .unwrap()
            .intent()
            .same_person());
        let ended = surface.ok("pairing.cancel", json!({"invitationId":id}));
        assert_eq!(ended["samePerson"], false);
    });
    let before = fixture.registry.pending_pairings().unwrap();
    let revision = fixture.registry.identity().unwrap().revision;
    blocking(|| {
        let mut surface = ProductClient::connect(address, &token);
        assert_eq!(
            surface.refused(
                "pairing.create",
                json!({"enrollee":"gateway","samePerson":true})
            ),
            "pairing_ineligible"
        );
    });
    assert_eq!(fixture.registry.pending_pairings().unwrap(), before);
    assert_eq!(fixture.registry.identity().unwrap().revision, revision);
    blocking(|| {
        use std::io::Write as _;

        // The ordinary bootstrap CLI credential names the Human owner. Caller
        // metadata (nessa-cli) does not turn that principal into an Integration.
        let credential = fixture.directory.path().join("owner-cli.token");
        nessa_local_storage::open(&credential, nessa_local_storage::OpenMode::CreateNew)
            .unwrap()
            .write_all(fixture.owner_token.as_bytes())
            .unwrap();
        let mut cli =
            nessa_server::cli::infrastructure::LocalGateway::connect(address, &credential).unwrap();
        let human = nessa_server::cli::application::invoke(
            &mut cli,
            "pairing.create",
            json!({"enrollee":"gateway","samePerson":true}),
        )
        .unwrap();
        assert_eq!(human["status"]["samePerson"], true);
        let id = invitation(&human["status"]);
        let read = nessa_server::cli::application::invoke(
            &mut cli,
            "pairing.status",
            json!({"invitationId":id}),
        )
        .unwrap();
        assert_eq!(read["samePerson"], true);
        let pending =
            nessa_server::cli::application::invoke(&mut cli, "pairing.pending", json!({})).unwrap();
        assert_eq!(pending["items"][0]["samePerson"], true);
        let record = fixture
            .registry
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
            "pairing.cancel",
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
            let created = owner.ok("pairing.create", json!({"enrollee":enrollee}));
            assert!(created["status"].get("samePerson").is_none());
            let id = invitation(&created["status"]);
            let read = owner.ok("pairing.status", json!({"invitationId":id}));
            assert!(read.get("samePerson").is_none());
            let pending = owner.ok("pairing.pending", json!({}));
            assert!(pending["items"][0].get("samePerson").is_none());
            let ended = owner.ok("pairing.cancel", json!({"invitationId":id}));
            assert!(ended.get("samePerson").is_none());
        });
        fixture.gateway.shutdown().await;
    }
}
