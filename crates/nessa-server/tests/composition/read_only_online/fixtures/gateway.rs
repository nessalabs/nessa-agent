//! Independent client/gateway processes use canonical credential, receiver and cache owners.
use super::{private_write, uuid, Setup};
use crate::app::dependencies::RuntimeDependencies;
use crate::composition::local_auth::SystemClock;
use crate::composition::native_pairing::{bind, prepare, start, NativeInputs};
use crate::composition::runtime_config::{RelayAddress, RuntimeConfig};
use crate::conversation::application::{
    ConversationRepository, RecordReadError, RecordReadFuture, RecordReadLease,
    RecordReadOperation, RecordReadResponse, RecordReadSource, ShareGrantTransition,
};
use crate::conversation::domain::Conversation;
use crate::conversation::domain::Creation;
use crate::product::{ProductDependencies, ProductRouteState};
use nessa_auth::adapters::pairing::{FilePairingState, ManualCode, OsEntropy};
use nessa_auth::application::credential_admin::RevokeCredentialRequest;
use nessa_auth::application::dto::{
    CredentialGrantDto, MembershipInputDto, MembershipRoleDto, MembershipStateDto,
    OrganizationInputDto, PrincipalInputDto, PrincipalKindDto, ResourceDto,
};
use nessa_auth::application::pairing::OwnerPhoneReservation;
use nessa_auth_adapters::cedar::CedarPolicyEvaluator;
use nessa_auth_adapters::local::{BootstrapRequest, DeviceStore, RegistryFile, SignInStore};
use nessa_conversation_stores::infrastructure::{
    LocalConversationStore, LocalReceiverAuthority, NessaCatalogueReadSource,
    NessaRecordReadSource, NessaRecordWatches,
};
use nessa_sdk::session_storage::queued_turn;

use nessa_auth::application::ports::Clock;
use nessa_auth::application::session::{AuthenticateSession, AuthenticatedSession};
use nessa_auth::domain::pairing::{
    ConsentClass, OwnerPhoneContext, OwnerPhoneRequestId, OwnerPhoneSource,
};
use nessa_auth::domain::{AudienceId, OrganizationId, PrincipalId, Resource, ResourceId};
use nessa_client_core::{
    pairing::{prepare_owner_phone, NativeEnrollmentClient},
    retained::RetainedEnrollmentClient,
};
use nessa_device_pairing::infrastructure::PairingOwnerCommands;
use nessa_protocol::pairing::wire::NativePairingStatus;
use nessa_sdk::providers::ProviderIdentity;
use nessa_sdk::session_storage::RecordStorage;
use nessa_sdk::sessions::{ExecutionSessionId, ProviderContext, SessionId};
use nessa_sdk::sessions::{SessionChange, SessionSaveUnit, SessionStorage};
use nessa_session_view::domain::ConversationId;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_session_view::read_scope::ReceiverReadScope;
use nessa_sync::replication::domain::Id;
use nessa_types::agents::AgentId;
use serde_json::json;
use std::io::{self, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use tokio::io::{stdin, AsyncBufReadExt, BufReader};
use tokio::runtime::Handle;

// Deterministic timing at the actual source port; replies still come from SDK storage.
struct GatedRead {
    source: Arc<NessaRecordReadSource>,
    storage: Arc<RecordStorage>,
    /// The paired receiver and the seeded conversation, known once the first
    /// start has paired the device.
    target: Arc<OnceLock<(String, SessionId)>>,
    authority: Arc<LocalReceiverAuthority>,
    initiator: PrincipalId,
    mode: String,
    pages: AtomicUsize,
    heads: Arc<HeadHold>,
    budget_head: PathBuf,
    live_capture_barrier: Option<PathBuf>,
    pair_source_entries: Option<(PathBuf, AtomicUsize)>,
}
/// Live mode's held head read: the head reads counted so far, the one
/// `hold` named (zero for none), and the `release` that lets it answer.
#[derive(Default)]
pub(super) struct HeadHold {
    count: AtomicUsize,
    held: AtomicUsize,
    release: tokio::sync::Notify,
    observed: AtomicUsize,
    began: OnceLock<Instant>,
}
/// Receipt of this fixture's wait lifetime; Drop alone names no timeout cause.
struct HeadWait<'a> {
    owner: &'a HeadHold,
    read: usize,
}
impl Drop for HeadWait<'_> {
    fn drop(&mut self) {
        self.owner.trace("head_wait_dropped", Some(self.read));
    }
}
impl HeadHold {
    /// Local observation order and elapsed time, without request payloads.
    pub(super) fn trace(&self, event: &str, read: Option<usize>) {
        let sequence = self.observed.fetch_add(1, Ordering::SeqCst) + 1;
        let elapsed = self.began.get_or_init(Instant::now).elapsed();
        eprintln!("record fixture semantic seq={sequence} elapsed_us={} event={event} head={read:?} held={}", elapsed.as_micros(), self.held.load(Ordering::SeqCst));
    }

    /// Hold the next head read while the semantic producer settles.
    pub(super) fn hold_next(&self) {
        self.held
            .store(self.count.load(Ordering::SeqCst) + 1, Ordering::SeqCst);
        self.trace("hold_armed", None);
    }
    pub(super) fn release(&self) {
        self.trace("release_notified", None);
        self.release.notify_one();
    }
    /// Hold the second head read from now: a `follow`'s discovery reads the
    /// first, its recheck pass the second.
    fn hold_recheck(&self) {
        let next = self.count.load(Ordering::SeqCst) + 2;
        self.held.store(next, Ordering::SeqCst);
    }
}
impl RecordReadSource for GatedRead {
    fn read<'a>(
        &'a self,
        admitted: ReceiverReadScope,
        operation: RecordReadOperation,
        lease: RecordReadLease,
    ) -> RecordReadFuture<'a, RecordReadResponse> {
        let page = matches!(&operation, RecordReadOperation::Page(_));
        Box::pin(async move {
            if let Some((path, entries)) = &self.pair_source_entries {
                let count = entries.fetch_add(1, Ordering::SeqCst) + 1;
                super::private_write(&path.with_extension(count.to_string()), b"");
            }
            let head = (!page).then(|| self.heads.count.fetch_add(1, Ordering::SeqCst) + 1);
            if !page && self.mode == "semantic" {
                self.heads.trace("head_entered", head);
            }
            // Source latency exercises the real socket phase owner (B1), not a
            // fabricated timeout reply. Successful reads still use SDK storage.
            match (self.mode.as_str(), head) {
                ("delayed-head", Some(1)) => tokio::time::sleep(Duration::from_secs(6)).await,
                // The recheck pass `hold` named answers only after `release`,
                // so a commit acknowledged in between lands while it reads
                // the head (read-only sync example, row W6).
                ("live" | "semantic", Some(count))
                    if count == self.heads.held.load(Ordering::SeqCst) =>
                {
                    let receipt = (self.mode == "semantic").then(|| {
                        self.heads.trace("head_wait_started", Some(count));
                        HeadWait {
                            owner: &self.heads,
                            read: count,
                        }
                    });
                    self.heads.release.notified().await;
                    if receipt.is_some() {
                        self.heads.trace("head_release_observed", Some(count));
                    }
                }
                ("timeout-head", Some(1)) => std::future::pending::<()>().await,
                ("budget-head", Some(1)) => {
                    super::private_write(&self.budget_head, b"");
                    std::future::pending::<()>().await;
                }
                // A cold first head read, as a loaded gateway answers it
                // (row W17); the next head read succeeds.
                ("preparing-head", Some(1)) => {
                    eprintln!(
                        "record fixture injected {:?}",
                        RecordReadError::SourcePreparing
                    );
                    return Err(RecordReadError::SourcePreparing);
                }
                ("cumulative-head", Some(count)) if count > 1 => {
                    tokio::time::sleep(Duration::from_secs(3)).await
                }
                ("cumulative-head", None) => tokio::time::sleep(Duration::from_secs(7)).await,
                _ => {}
            }
            let started = std::time::Instant::now();
            let response = self.source.read(admitted, operation, lease).await;
            if !page && self.mode == "semantic" {
                self.heads.trace("head_source_returned", head);
            }
            if let Err(error) = &response {
                eprintln!(
                    "record fixture page={page} head={head:?} after {:?}: {error:?}",
                    started.elapsed()
                );
            }
            let response = response?;
            if let Some(root) = &self.live_capture_barrier {
                let pending = root.join(if page {
                    "live-page.pending"
                } else {
                    "live-head.pending"
                });
                match std::fs::rename(&pending, pending.with_extension("observed")) {
                    Ok(()) if !page && root.join("live-head.pause").exists() => {
                        std::future::pending::<()>().await;
                    }
                    Ok(()) => {}
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(error) => panic!("live capture barrier: {error}"),
                }
            }
            if !page && self.mode == "before-page" && head == Some(3) {
                self.authority
                    .change(
                        self.target.get().unwrap().0.clone(),
                        None,
                        false,
                        self.initiator.clone(),
                        uuid(),
                    )
                    .await
                    .unwrap();
            }
            if page {
                let count = self.pages.fetch_add(1, Ordering::SeqCst) + 1;
                if self.mode == "epoch" && count == 1 {
                    self.authority
                        .change(
                            self.target.get().unwrap().0.clone(),
                            None,
                            false,
                            self.initiator.clone(),
                            uuid(),
                        )
                        .await
                        .unwrap();
                }
                if self.mode == "append" && count == 1 {
                    let conversation = self.target.get().unwrap().1.clone();
                    let lease = self.storage.open(conversation.clone()).await.unwrap();
                    let mut snapshot = lease
                        .load()
                        .await
                        .unwrap()
                        .into_published(&conversation)
                        .unwrap()
                        .0
                        .unwrap();
                    let before = snapshot.provider_context.clone();
                    snapshot.provider_context = ProviderContext::recorded_after(
                        ExecutionSessionId::new("later-source-context").unwrap(),
                        0,
                    );
                    let after = snapshot.provider_context.clone();
                    lease
                        .save_changes(
                            lease.load().await.unwrap().binding().clone(),
                            vec![SessionSaveUnit::new(vec![SessionChange::ProviderContext {
                                before,
                                after,
                            }])
                            .unwrap()],
                        )
                        .await
                        .unwrap();
                    drop(lease);
                }
                if self.mode == "disconnect" && count == 2 {
                    std::process::exit(0);
                }
            }
            Ok(response)
        })
    }
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn gateway_child() {
    let Ok(root) = std::env::var("NESSA_ONLINE_GATEWAY") else {
        return;
    };
    let root = Path::new(&root);
    nessa_local_storage::create_directory(root).unwrap();
    let file = Arc::new(
        RegistryFile::open(
            root,
            "credentials.json",
            std::sync::Arc::new(nessa_auth_adapters::cedar::CedarPolicyEvaluator::new().unwrap()),
        )
        .unwrap(),
    );
    let auth = Arc::new(SignInStore::new(Arc::clone(&file)));
    let devices = Arc::new(DeviceStore::new(Arc::clone(&file)));
    // "regrant": the receiver policy revision changes, which moves every
    // active receiver to a new access epoch; the device's next status reports
    // it, and the saved cache scope no longer matches.
    let policy = match std::env::var("NESSA_ONLINE_GATE").as_deref() {
        Ok("regrant") => "regrant-policy".to_owned(),
        _ => CedarPolicyEvaluator::profile_digest(),
    };
    let receivers = Arc::new(
        LocalReceiverAuthority::open(
            &root.join("receivers.sqlite3"),
            &policy,
            Arc::new(SystemClock),
        )
        .unwrap(),
    );
    let setup_path = root.join("setup.json");
    let first_start = !setup_path.exists();
    let (gateway, organization, owner, owner_evidence) = if first_start {
        let gateway = uuid();
        let organization = uuid();
        let owner = uuid();
        let grant = |action: &str| CredentialGrantDto {
            action: action.into(),
            resource: ResourceDto {
                organization_id: organization.clone(),
                id: gateway.clone(),
            },
        };
        let boot = auth
            .bootstrap(BootstrapRequest {
                gateway_id: gateway.clone(),
                organization: OrganizationInputDto {
                    id: organization.clone(),
                },
                principal: PrincipalInputDto {
                    id: owner.clone(),
                    kind: PrincipalKindDto::Human,
                    display_name: Some("Ada".to_owned()),
                },
                membership: MembershipInputDto {
                    id: uuid(),
                    principal_id: owner.clone(),
                    organization_id: organization.clone(),
                    role: MembershipRoleDto::Admin,
                    state: MembershipStateDto::Active,
                },
                credential_id: uuid(),
                issued_at: SystemClock.unix_seconds(),
                expires_at: None,
                grants: nessa_types::permissions::owner()
                    .into_iter()
                    .map(grant)
                    .collect(),
            })
            .unwrap();
        (gateway, organization, owner, Some(boot.evidence))
    } else {
        let setup = serde_json::from_slice::<Setup>(&std::fs::read(&setup_path).unwrap()).unwrap();
        (setup.gateway, setup.organization, setup.owner, None)
    };
    // The real native composition: key restored or first published, then the
    // listener, on the address the first start chose and every restart keeps.
    let mode = std::env::var("NESSA_ONLINE_GATE").unwrap_or_default();
    let issued_owner = mode == "record-head-owner-pilot";
    let (address, listener) = match std::fs::read_to_string(root.join("native-address")) {
        Ok(address) => (address.parse().unwrap(), None),
        Err(_) if issued_owner => {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            (listener.local_addr().unwrap(), Some(listener))
        }
        Err(_) => ("127.0.0.1:0".parse().unwrap(), None),
    };
    // `NESSA_ONLINE_RELAY`: the gateway registered at a real relay, so a
    // reader whose direct dial fails reads through it, whatever the mode.
    // `here` serves that relay in this process; anything else is the
    // address of one the test serves, which outlives this gateway.
    let relay = match std::env::var("NESSA_ONLINE_RELAY").as_deref() {
        Ok("here") => Some(serve_relay(root).await),
        Ok(address) => Some(note_relay(root, address.to_owned())),
        Err(_) => None,
    };
    let mut native = json!({
        "listenAddress": address.to_string(),
        "relay": relay.as_ref().map(RelayAddress::as_str),
    });
    if matches!(
        mode.as_str(),
        "record-head-probe"
            | "record-head-probe-revoked"
            | "record-head-native-pilot"
            | "record-head-owner-pilot"
            | "record-page-pair"
    ) {
        native["recordCarrier"] = json!(true);
    }
    let config = RuntimeConfig::parse(&serde_json::to_vec(&json!({"native": native})).unwrap())
        .unwrap()
        .native
        .unwrap();
    let (prepared, commands, _peers) = prepare(
        &config,
        NativeInputs {
            namespace: root.to_path_buf(),
            devices: devices.clone(),
            registry: auth.clone(),
            policy: Arc::new(CedarPolicyEvaluator::new().unwrap()),
            receivers: receivers.clone(),
            clock: Arc::new(SystemClock),
            deadline_clock: RuntimeDependencies::default().clock,
            gateway: Resource::new(
                OrganizationId::new(organization.clone()).unwrap(),
                ResourceId::new(gateway.clone()).unwrap(),
            ),
            audience: AudienceId::new(gateway.clone()).unwrap(),
            org_relay: None,
        },
    )
    .await
    .unwrap();
    let metadata = Arc::new(
        LocalConversationStore::open(&root.join("metadata.sqlite3"))
            .unwrap()
            .with_access_policy(crate::conversation_test_support::access_policy()),
    );
    let storage = Arc::new(RecordStorage::new(root.join("source")).unwrap());
    storage.initialize().await.unwrap();
    let record = Arc::new(NessaRecordReadSource::new(
        storage.clone(),
        Id::new(&gateway).unwrap(),
        Handle::current(),
    ));
    // Gated reads need the receiver, known after the first start pairs.
    let receiver_slot = Arc::new(OnceLock::new());
    let heads = Arc::new(HeadHold::default());
    let semantic =
        (mode == "semantic").then(|| super::semantic::prepare(storage.clone(), metadata.clone()));
    let follows = matches!(
        mode.as_str(),
        "live" | "preparing-head" | "catalogue" | "record-head-native-pilot" | "granted-peer-view"
    )
    .then(|| super::semantic::reader(storage.clone(), metadata.clone()));
    let mut state = ProductRouteState::new(
        ResourceId::new(gateway.clone()).unwrap(),
        OrganizationId::new(organization.clone()).unwrap(),
        AudienceId::new(gateway.clone()).unwrap(),
        ProductDependencies {
            owner_phone_purpose: devices.clone(),
            owner_phone_policy: Arc::new(
                nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator::new()
                    .unwrap(),
            ),
            owner_phone_receivers: if issued_owner {
                Some(receivers.clone())
            } else {
                None
            },
            verifier: auth.clone(),
            access: auth.clone(),
            clock: Arc::new(SystemClock),
            policy: Arc::new(CedarPolicyEvaluator::new().unwrap()),
            uptime_clock: RuntimeDependencies::default().clock,
            agents: Arc::new(
                nessa_gateway::product::shown_agents::stand_in::ListedAgents::default(),
            ),
        },
    )
    .with_build_version(nessa_gateway_host::env::VERSION)
    .with_passive_read(
        receivers.clone(),
        metadata.clone(),
        metadata.clone(),
        crate::conversation_test_support::access_policy(),
    )
    // The same producers `composition::local_auth` composes, over the same
    // storage and metadata owners the reads use.
    .with_change_watches(
        Arc::new(NessaRecordWatches::new(storage.clone())),
        metadata.clone(),
    )
    .with_record_source(Arc::new(GatedRead {
        source: record.clone(),
        storage: storage.clone(),
        target: receiver_slot.clone(),
        authority: receivers.clone(),
        initiator: PrincipalId::new(owner.clone()).unwrap(),
        mode: mode.clone(),
        pages: AtomicUsize::new(0),
        heads: heads.clone(),
        budget_head: root.join("budget-head-entered"),
        live_capture_barrier: matches!(
            mode.as_str(),
            "record-head-native-pilot" | "record-head-owner-pilot"
        )
        .then(|| root.to_owned()),
        pair_source_entries: (mode == "record-page-pair")
            .then(|| (root.join("pair-source-entries"), AtomicUsize::new(0))),
    }))
    .with_catalogue_source(Arc::new(NessaCatalogueReadSource::new(
        metadata.clone(),
        crate::conversation_test_support::access_policy(),
        Id::new(&gateway).unwrap(),
    )));
    if let Some(service) = follows {
        state = state
            .with_conversations(service)
            // The model the setup conversation was created with.
            .with_shown_agents(Arc::new(
                nessa_gateway::product::shown_agents::stand_in::ListedAgents::of(
                    super::semantic::catalog_for("model"),
                ),
            ));
    }
    if let Some(corpus) = &semantic {
        state = state
            .with_conversations(corpus.service.clone())
            .with_shown_agents(Arc::new(
                nessa_gateway::product::shown_agents::stand_in::ListedAgents::of(
                    super::semantic::catalog(),
                ),
            ));
    }
    // `NESSA_TUNNEL_PROGRAM`: the web tunnel is on, quick, with that program
    // standing in for cloudflared, as the stress check runs it.
    #[cfg(unix)]
    let prepared = match std::env::var_os("NESSA_TUNNEL_PROGRAM") {
        Some(_) => prepared.with_tunnel(crate::composition::tunnel::prepare(
            root,
            &crate::composition::runtime_config::TunnelConfig {
                ingress: std::net::TcpListener::bind("127.0.0.1:0")
                    .unwrap()
                    .local_addr()
                    .unwrap(),
                mode: nessa_device_pairing::tunnel::application::TunnelMode::Quick,
                hostname: None,
            },
        )),
        None => prepared,
    };
    let prepared = if mode == "record-page-pair" {
        prepared.with_record_page_pair()
    } else {
        prepared
    };
    let prepared = match listener {
        Some(listener) => prepared.keep_bound_socket(listener),
        None => prepared,
    };
    let (sessions, follows) = crate::composition::sessions_area::sessions(&state, None, None);
    let state = state.with_areas(sessions).with_follow_openers(
        nessa_gateway_frame::FollowOpeners::new()
            .and(Arc::new(follows))
            .and(Arc::new(nessa_gateway_people::GrantsFollow::new(Some((
                receivers.clone(),
                metadata.clone(),
            ))))),
    );
    let bound = bind(prepared, RuntimeDependencies::default().clock, state)
        .await
        .unwrap();
    let native = bound.local_address();
    if first_start {
        private_write(&root.join("native-address"), native.to_string().as_bytes());
    }
    let (failure, _failed) = tokio::sync::watch::channel(None);
    let _running = start(bound, failure);
    let setup = match owner_evidence {
        // First start: pair this test's device through the real listener.
        Some(evidence) => {
            let session = AuthenticateSession {
                policy: &nessa_auth_adapters::cedar::CedarPolicyEvaluator::new().unwrap(),
                verifier: auth.as_ref(),
                access: auth.as_ref(),
                clock: &SystemClock,
            }
            .execute(&evidence, &AudienceId::new(gateway.clone()).unwrap())
            .await
            .unwrap();
            let (receiver, epoch, credential, claimed_device_key) = if issued_owner {
                pair_issued_owner(&commands, &session, root, native, &gateway).await
            } else {
                let class = if mode == "granted-peer-view" {
                    ConsentClass::PeerRead
                } else {
                    ConsentClass::DeviceRead
                };
                pair_device(&commands, &session, root, native, "device", class).await
            };
            // Live mode follows two devices on this one gateway (L8); only
            // it pays for the second pairing.
            let (second_receiver, second_credential) = if mode == "live" {
                let (receiver, _, credential, _) = pair_device(
                    &commands,
                    &session,
                    root,
                    native,
                    "device-b",
                    ConsentClass::DeviceRead,
                )
                .await;
                private_write(
                    &root.join("profile-b.json"),
                    &serde_json::to_vec(&json!({"stateRoot":root,"stateDirectory":"device-b",
                        "cache":root.join("device-b-cache.sqlite3"),
                        "gatewayAddress":native.to_string()}))
                    .unwrap(),
                );
                (Some(receiver), Some(credential))
            } else {
                (None, None)
            };
            let setup = Setup {
                gateway: gateway.clone(),
                organization: organization.clone(),
                owner: owner.clone(),
                credential,
                claimed_device_key,
                receiver,
                epoch,
                second_receiver,
                second_credential,
                conversation: uuid(),
                empty: uuid(),
            };
            private_write(&setup_path, &serde_json::to_vec(&setup).unwrap());
            private_write(
                &root.join("profile.json"),
                &serde_json::to_vec(&json!({"stateRoot":root,"stateDirectory":"device",
                    "cache":root.join("device-cache.sqlite3"),
                    "gatewayAddress":native.to_string()}))
                .unwrap(),
            );
            setup
        }
        None => serde_json::from_slice::<Setup>(&std::fs::read(&setup_path).unwrap()).unwrap(),
    };
    receiver_slot
        .set((
            setup.receiver.clone(),
            SessionId::new(setup.conversation.clone()).unwrap(),
        ))
        .unwrap();
    if matches!(mode.as_str(), "revoke" | "record-head-probe-revoked") {
        // The owner revokes the device's credential: its enrollment ends
        // Terminal(CredentialRevoked) and its next pinned status says so.
        auth.revoke_sync(RevokeCredentialRequest {
            request_id: uuid(),
            issuer_principal_id: setup.owner.clone(),
            credential_id: setup.credential.clone(),
            revoked_at: SystemClock.unix_seconds(),
        })
        .unwrap();
    }
    if let Some(corpus) = semantic {
        super::semantic::serve(root, &setup, metadata, corpus, heads).await;
        return;
    }
    for (target, large) in [(&setup.conversation, true), (&setup.empty, false)] {
        let id = ConversationId::new(target).unwrap();
        if metadata.load(&id).await.unwrap().is_none() {
            metadata
                .create(Conversation::new(
                    id,
                    Creation::new(
                        nessa_auth::domain::Owner::person(
                            OrganizationId::new(setup.organization.clone()).unwrap(),
                            PrincipalId::new(setup.owner.clone()).unwrap(),
                        ),
                        PrincipalId::new(setup.owner.clone()).unwrap(),
                        "setup".into(),
                        uuid(),
                        SystemClock.unix_milliseconds(),
                    )
                    .unwrap(),
                    AgentId::CLAUDE,
                    ConversationModelId::new("model").unwrap(),
                    ConversationApprovalMode::Ask,
                ))
                .await
                .unwrap();
            if large || mode != "granted-peer-view" {
                share_with_devices(
                    metadata.as_ref(),
                    &ConversationId::new(target).unwrap(),
                    &setup,
                )
                .await;
            }
            let session = SessionId::new(target).unwrap();
            let lease = storage.open(session.clone()).await.unwrap();
            if large {
                let provider = ProviderIdentity::new("provider", "model", "workspace").unwrap();
                let mut context = ProviderContext::Absent;
                let mut changes = vec![SessionChange::Opened {
                    id: session.clone(),
                    provider: provider.clone(),
                    context: context.clone(),
                }];
                for index in 0..300 {
                    let next = ProviderContext::recorded_after(
                        ExecutionSessionId::new(format!("{index:05}{}", "x".repeat(240))).unwrap(),
                        0,
                    );
                    changes.push(SessionChange::ProviderContext {
                        before: context,
                        after: next.clone(),
                    });
                    context = next;
                }
                if mode == "phone-files" {
                    changes.push(stored_phone_file(&setup.owner));
                }
                lease
                    .save_changes(
                        lease.load().await.unwrap().binding().clone(),
                        vec![SessionSaveUnit::new(changes).unwrap()],
                    )
                    .await
                    .unwrap();
            }
            drop(lease);
        }
    }
    if mode == "catalogue" {
        super::catalogue::serve(&setup, metadata).await;
        return;
    }
    if mode == "live" {
        tokio::spawn(live_control(
            storage.clone(),
            SessionId::new(setup.conversation.clone()).unwrap(),
            receivers.clone(),
            LiveDevices {
                auth: auth.clone(),
                receiver: setup.receiver.clone(),
                second_receiver: setup.second_receiver.clone().unwrap(),
                second_credential: setup.second_credential.clone().unwrap(),
            },
            PrincipalId::new(setup.owner.clone()).unwrap(),
            heads,
        ));
    }
    eprintln!("record fixture seed committed; publishing ONLINE_READY");
    println!("ONLINE_READY");
    io::stdout().flush().unwrap();
    if matches!(
        mode.as_str(),
        "record-head-native-pilot" | "record-head-owner-pilot" | "granted-peer-view"
    ) {
        record_pilot_control(
            &storage,
            &setup,
            metadata.as_ref(),
            issued_owner.then_some(auth.as_ref()),
        )
        .await;
        return;
    }
    // Serve until the test kills this process.
    std::future::pending::<()>().await;
}

async fn record_pilot_control(
    storage: &RecordStorage,
    setup: &Setup,
    metadata: &LocalConversationStore,
    owner_registry: Option<&SignInStore>,
) {
    let conversation = SessionId::new(setup.conversation.clone()).unwrap();
    let mut lines = BufReader::new(stdin()).lines();
    let mut commits = 0;
    let mut revoked = false;
    while let Some(action) = lines.next_line().await.unwrap() {
        if action == "revoke" {
            assert!(!revoked, "record pilot accepts one revocation");
            if let Some(auth) = owner_registry {
                auth.revoke_sync(RevokeCredentialRequest {
                    request_id: uuid(),
                    issuer_principal_id: setup.owner.clone(),
                    credential_id: setup.credential.clone(),
                    revoked_at: SystemClock.unix_seconds(),
                })
                .unwrap();
            } else {
                change_device_grants(
                    metadata,
                    &ConversationId::new(&setup.conversation).unwrap(),
                    setup,
                    ShareGrantTransition::Revoke,
                )
                .await;
            }
            revoked = true;
            println!("DONE revoke");
            io::stdout().flush().unwrap();
            continue;
        }
        assert_eq!(action, "commit");
        commits += 1;
        let append = append_fixture_context(storage, &conversation, commits);
        if tokio::time::timeout(Duration::from_secs(20), append)
            .await
            .is_err()
        {
            eprintln!("record fixture append exceeded its 20 s budget");
            panic!("record pilot append must commit within 20 s");
        }
        println!("DONE commit");
        io::stdout().flush().unwrap();
    }
}

async fn append_fixture_context(storage: &RecordStorage, conversation: &SessionId, commits: u64) {
    let lease = storage.open(conversation.clone()).await.unwrap();
    let loaded = lease.load().await.unwrap();
    let binding = loaded.binding().clone();
    let mut snapshot = loaded.into_published(conversation).unwrap().0.unwrap();
    let before = snapshot.provider_context.clone();
    snapshot.provider_context = ProviderContext::recorded_after(
        ExecutionSessionId::new(format!("live-commit-{commits}")).unwrap(),
        0,
    );
    let after = snapshot.provider_context.clone();
    lease
        .save_changes(
            binding,
            vec![
                SessionSaveUnit::new(vec![SessionChange::ProviderContext { before, after }])
                    .unwrap(),
            ],
        )
        .await
        .unwrap();
}

/// The two paired devices a live gateway accepts control lines for.
struct LiveDevices {
    auth: Arc<SignInStore>,
    receiver: String,
    second_receiver: String,
    second_credential: String,
}

/// Live mode's control lines, each answered with `DONE <line>` once its effect
/// is durable: `commit` appends one provider-context save to the conversation
/// through this process's own storage owner, so its committed-change watch
/// wakes the subscriptions; `revoke` removes the first device's receiver binding, as an
/// owner would, and `revoke b` the second device's. `revoke-credential b`
/// revokes that device's issued credential, the same registry write mode
/// `revoke` uses for the first device. `hold` makes the next `follow`'s
/// recheck pass wait at its head read until `release`.
async fn live_control(
    storage: Arc<RecordStorage>,
    conversation: SessionId,
    receivers: Arc<LocalReceiverAuthority>,
    LiveDevices {
        auth,
        receiver,
        second_receiver: second,
        second_credential,
    }: LiveDevices,
    owner: PrincipalId,
    heads: Arc<HeadHold>,
) {
    let mut lines = BufReader::new(stdin()).lines();
    let mut commits = 0_u64;
    while let Ok(Some(line)) = lines.next_line().await {
        match line.as_str() {
            "commit" => {
                commits += 1;
                append_fixture_context(&storage, &conversation, commits).await;
            }
            "revoke" | "revoke b" => {
                let target = if line == "revoke" { &receiver } else { &second };
                receivers
                    .change(target.clone(), None, false, owner.clone(), uuid())
                    .await
                    .unwrap();
            }
            "revoke-credential b" => {
                auth.revoke_sync(RevokeCredentialRequest {
                    request_id: uuid(),
                    issuer_principal_id: owner.as_str().to_owned(),
                    credential_id: second_credential.clone(),
                    revoked_at: SystemClock.unix_seconds(),
                })
                .unwrap();
            }
            "hold" => heads.hold_recheck(),
            "release" => heads.release.notify_one(),
            other => panic!("unknown live control {other}"),
        }
        println!("DONE {line}");
        io::stdout().flush().unwrap();
    }
}

/// Serve a relay on a fresh local port for the rest of this process, and
/// note its address.
async fn serve_relay(root: &Path) -> RelayAddress {
    use crate::relay::{
        application::{Relay, RelayLimits},
        infrastructure::{serve_tcp, Ed25519Proofs, OsRelayEntropy},
    };
    use crate::timer::{Timer, TokioTimer};
    let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = socket.local_addr().unwrap().to_string();
    let noted = note_relay(root, address);
    let timer: Arc<dyn Timer> = Arc::new(TokioTimer::new());
    let relay = Relay::new(
        timer.clone(),
        Arc::new(OsRelayEntropy),
        Arc::new(Ed25519Proofs),
        RelayLimits::default(),
    );
    tokio::spawn(serve_tcp(
        socket,
        relay,
        timer,
        std::future::pending::<()>(),
    ));
    noted
}

/// Note `address` in `relay-address` for the reading test, in place of
/// whatever relay the last process noted.
fn note_relay(root: &Path, address: String) -> RelayAddress {
    let noted = root.join("relay-address");
    match std::fs::remove_file(&noted) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => panic!("{error}"),
        _ => {}
    }
    private_write(&noted, address.as_bytes());
    RelayAddress::try_from(address).unwrap()
}

async fn pair_issued_owner(
    commands: &PairingOwnerCommands,
    session: &AuthenticatedSession,
    root: &Path,
    native: SocketAddr,
    gateway: &str,
) -> (String, u64, String, [u8; 32]) {
    let context = session.context();
    let source = OwnerPhoneSource::new(
        context.principal_id().clone(),
        context.membership_id().clone(),
        context.audience_id().clone(),
        context.credential_id().clone(),
        Resource::new(
            context.organization_id().clone(),
            ResourceId::new(gateway).unwrap(),
        ),
    )
    .unwrap();
    let (address, pin) = commands.native_endpoint().unwrap();
    assert_eq!(address, native);
    let reservation = OwnerPhoneReservation::new(
        OwnerPhoneRequestId::new([31; 16]).unwrap(),
        OwnerPhoneContext::new(source, pin, native).unwrap(),
    );
    let directory = Path::new("device");
    nessa_local_storage::create_directory_beneath(root, directory).unwrap();
    let device = Arc::new(FilePairingState::open(root, directory).unwrap());
    let expected =
        Arc::new(prepare_owner_phone(device.as_ref(), reservation, &mut OsEntropy).unwrap());
    let active = commands
        .authorize_phone(session, expected.original().clone(), *expected.signature())
        .await
        .unwrap();
    assert!(active.stopped.is_none());
    let client = RetainedEnrollmentClient::owner_phone(
        device,
        root.join(directory).join("retained.sqlite3"),
        Arc::new(SystemClock),
        RuntimeDependencies::default().clock,
    )
    .unwrap();
    let status = client
        .status_owner_phone(TcpStream::connect(native).unwrap(), expected.clone(), None)
        .await
        .unwrap();
    let Some(NativePairingStatus::Active {
        credential,
        receiver,
        access_epoch,
        ..
    }) = status.status_if_settled()
    else {
        panic!("signed owner authorization must issue an actual settled receiver");
    };
    assert!(status.purge().is_none());
    assert_eq!(active.access_epoch, Some(*access_epoch));
    assert_eq!(active.original.record().credential(), Some(credential));
    client.shutdown().await;
    (
        receiver.as_str().to_owned(),
        *access_epoch,
        credential.as_str().to_owned(),
        *expected.original().device_key().bytes(),
    )
}

/// Pair one device through the real listener, its private state under
/// `directory`: create a code, enroll the device's key with it, approve the
/// claimed key and read Active. Returns its receiver, epoch and credential.
async fn pair_device(
    commands: &PairingOwnerCommands,
    session: &AuthenticatedSession,
    root: &Path,
    native: SocketAddr,
    directory: &str,
    class: ConsentClass,
) -> (String, u64, String, [u8; 32]) {
    let created = commands.create(session, class, false).await.unwrap();
    let code = ManualCode::parse(created.code().expose_bytes()).unwrap();
    nessa_local_storage::create_directory_beneath(root, Path::new(directory)).unwrap();
    let device = Arc::new(FilePairingState::open(root, Path::new(directory)).unwrap());
    let client =
        NativeEnrollmentClient::enrolling(class, device, RuntimeDependencies::default().clock);
    let claimed = client
        .enroll(TcpStream::connect(native).unwrap(), code, OsEntropy)
        .await
        .unwrap();
    assert!(matches!(claimed, NativePairingStatus::Claimed(_)));
    let id = created.record().id();
    let record = commands.status(session, id).await.unwrap();
    let (_, key) = record.claim_binding().unwrap();
    let approved = commands.approve(session, id, key).await.unwrap().record;
    let (receiver, epoch) = approved.receiver_binding().unwrap();
    let credential = approved.credential().unwrap().as_str().to_owned();
    let active = client
        .status(TcpStream::connect(native).unwrap(), None)
        .await
        .unwrap();
    assert!(matches!(active, NativePairingStatus::Active { .. }));
    client.shutdown().await;
    (
        receiver.as_str().to_owned(),
        epoch,
        credential,
        *key.bytes(),
    )
}

/// The owner shares a fixture conversation with every device the fixture
/// paired: a paired device reads only what it was granted (issue 704).
pub(super) async fn share_with_devices(
    metadata: &LocalConversationStore,
    id: &ConversationId,
    setup: &Setup,
) {
    change_device_grants(
        metadata,
        id,
        setup,
        ShareGrantTransition::Grant(crate::conversation::domain::ShareAccess::read()),
    )
    .await;
}
async fn change_device_grants(
    metadata: &LocalConversationStore,
    id: &ConversationId,
    setup: &Setup,
    transition: ShareGrantTransition,
) {
    let devices = [
        Some((setup.receiver.clone(), setup.credential.clone())),
        setup
            .second_receiver
            .clone()
            .zip(setup.second_credential.clone()),
    ];
    for (receiver, credential) in devices.into_iter().flatten() {
        let receipt = crate::conversation::application::ShareGrants::change(
            metadata,
            crate::conversation::application::ShareGrantChange {
                transition: transition.clone(),
                conversation_id: id.clone(),
                principal_id: Some(PrincipalId::new(format!("grantee-{receiver}")).unwrap()),
                receiver_id: Some(receiver),
                credential_id: nessa_auth::domain::CredentialId::new(credential).unwrap(),
                expected_policy_revision: None,
                initiator: crate::conversation::application::ConversationCaller {
                    organization_id: OrganizationId::new(setup.organization.clone()).unwrap(),
                    principal_id: PrincipalId::new(setup.owner.clone()).unwrap(),
                    surface_id: "setup".into(),
                    action_id: uuid(),
                    person: None,
                },
                at_ms: SystemClock.unix_milliseconds(),
            },
        )
        .await
        .unwrap();
        assert!(receipt.applied);
    }
}

/// Stored metadata for the native reader; this fixture claims no file delivery.
fn stored_phone_file(owner: &str) -> SessionChange {
    use nessa_sdk::{
        executions::{ExecutionId, Initiation},
        prompts::{UploadedFileReference, UserMessage},
        values::{MediaType, Sha256Digest},
    };
    use nessa_sdk::{
        executions::{ExecutionRequest, SubmissionMode},
        permissions::ActionContext,
        sessions::{InvocationRecord, SubmissionAcknowledgement},
    };
    let reference = UploadedFileReference::new(
        Sha256Digest::from_bytes([7; 32]),
        MediaType::parse("application/pdf").unwrap(),
        12,
        "native-report.pdf".into(),
    )
    .unwrap();
    SessionChange::InputAccepted(Box::new(queued_turn::waiting(InvocationRecord {
        target_event_offset: None,
        resumed_from: None,
        decline: None,
        cancellation_delivery: None,
        submission: SubmissionMode::Queued,
        request: ExecutionRequest {
            execution_id: ExecutionId::new("phone-file").unwrap(),
            user_message: UserMessage::new(None, vec![], vec![], vec![reference]).unwrap(),
            estimated_input_tokens: 1,
            reserved_output_tokens: 1,
        },
        actor: ActionContext::new(owner, "native-fixture", "phone-file").unwrap(),
        initiation: Initiation::owner(),
        host_facts: None,
        notes: vec![],
        handoff: None,
        acknowledgement: SubmissionAcknowledgement::Pending,
        events: vec![],
        scheduling: vec![],
        provider_report: None,
        local_cancellation: None,
        stop_asked: None,
        local_outcome: None,
        result: None,
    })))
}
