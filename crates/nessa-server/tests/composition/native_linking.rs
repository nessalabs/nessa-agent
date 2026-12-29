use super::*;
use crate::composition::runtime_config::{RuntimeConfig, MAX_CONFIG_BYTES};
use crate::mcp_servers::application::StoreLock;
use nessa_conversation_local::mcp_servers::infrastructure::{ConfigCheck, ConfigFiles};
use nessa_device_pairing::application::LinkingAuditUnavailable;
use nessa_protocol::relay::DEFAULT_NATIVE_RELAY;
use nessa_sdk::clock::RuntimeClock;
use std::sync::Mutex;

#[derive(Default)]
struct Files {
    bytes: Mutex<Option<Vec<u8>>>,
    held: bool,
    failing: std::sync::atomic::AtomicBool,
}
impl ConfigFiles for Files {
    fn read(&self, _limit: usize) -> std::io::Result<Option<Vec<u8>>> {
        Ok(self.bytes.lock().unwrap().clone())
    }
    fn publish(&self, bytes: &[u8]) -> std::io::Result<Published> {
        if self.failing.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(std::io::ErrorKind::StorageFull.into());
        }
        *self.bytes.lock().unwrap() = Some(bytes.to_vec());
        Ok(Published::Durable)
    }
    fn try_lock(&self) -> std::io::Result<Option<StoreLock>> {
        Ok((!self.held).then(|| Box::new(()) as StoreLock))
    }
}

#[derive(Default)]
struct Audit {
    records: Mutex<Vec<LinkingAuditPhase>>,
    subjects: Mutex<Vec<LinkingSubject>>,
    runs: Mutex<Vec<nessa_telemetry::RunId>>,
    initiators: Mutex<Vec<LinkingInitiator>>,
    refuse: Option<fn(&LinkingAuditPhase) -> bool>,
}
impl LinkingAudit for Audit {
    fn record(&self, record: &LinkingAuditRecord) -> Result<(), LinkingAuditUnavailable> {
        if self.refuse.is_some_and(|refuse| refuse(&record.phase)) {
            return Err(LinkingAuditUnavailable);
        }
        self.initiators
            .lock()
            .unwrap()
            .push(record.initiator.clone());
        self.records.lock().unwrap().push(record.phase.clone());
        self.subjects.lock().unwrap().push(record.subject.clone());
        self.runs.lock().unwrap().push(Run::here().id());
        Ok(())
    }
}

fn caller() -> LinkingCaller {
    LinkingCaller {
        organization_id: "org".into(),
        principal_id: "owner".into(),
        credential_id: "panel".into(),
    }
}

fn files(json: Option<&str>) -> Arc<Files> {
    Arc::new(Files {
        bytes: Mutex::new(json.map(|text| text.as_bytes().to_vec())),
        held: false,
        failing: Default::default(),
    })
}

fn native(files: &Files) -> Option<Value> {
    let bytes = files.bytes.lock().unwrap().clone()?;
    let document: Value = serde_json::from_slice(&bytes).unwrap();
    document.get("native").cloned()
}

struct Linking {
    linking: ConfigLinking,
    restart: Arc<SelfRestart>,
    audit: Arc<Audit>,
}

fn linking_with(files: Arc<Files>, running: bool, audit: Audit) -> Linking {
    let restart = Arc::new(SelfRestart::default());
    let audit = Arc::new(audit);
    let config = Arc::new(ConfigJson::new(
        files,
        ConfigCheck {
            limit: MAX_CONFIG_BYTES,
            parses: Box::new(|bytes| RuntimeConfig::parse(bytes).is_ok()),
        },
        Arc::new(RuntimeClock::new()),
    ));
    Linking {
        linking: ConfigLinking::new(
            config,
            audit.clone(),
            LinkingSwitch::new(running),
            restart.clone(),
        ),
        restart,
        audit,
    }
}

fn linking(files: Arc<Files>, running: bool) -> Linking {
    linking_with(files, running, Audit::default())
}

impl Linking {
    async fn set(&self, enabled: bool) -> Result<LinkingChange, LinkingError> {
        self.linking.set(caller(), enabled).await
    }
    async fn choose(&self, devices: AccountDevices) -> Result<AccountDevices, LinkingError> {
        self.linking
            .set_account_devices(caller(), "request".into(), devices)
            .await
    }
    fn records(&self) -> Vec<LinkingAuditPhase> {
        self.audit.records.lock().unwrap().clone()
    }
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn off_at(address: &str) -> String {
    format!(r#"{{"native":{{"enabled":false,"listenAddress":"{address}"}}}}"#)
}

#[tokio::test]
async fn on_names_the_default_address_and_relay_and_keeps_the_rest() {
    let files = files(Some(r#"{"session":{"handshakeTimeoutMs":1000}}"#));
    let linking = linking(files.clone(), true);
    assert_eq!(
        linking.set(true).await,
        Ok(LinkingChange {
            enabled: true,
            applies: LinkingApply::Restarting
        })
    );
    assert_eq!(
        native(&files),
        Some(serde_json::json!({
            "listenAddress": "0.0.0.0:47650",
            "relay": DEFAULT_NATIVE_RELAY,
        }))
    );
    let bytes = files.bytes.lock().unwrap().clone().unwrap();
    let parsed = RuntimeConfig::parse(&bytes).unwrap();
    assert!(parsed.session().is_ok());
    assert_eq!(
        parsed.native.unwrap().relay.unwrap().as_str(),
        DEFAULT_NATIVE_RELAY
    );
    assert_eq!(
        linking.records(),
        [
            LinkingAuditPhase::Requested,
            LinkingAuditPhase::Applied {
                applies: LinkingApply::Restarting,
                written: true,
                moved: None,
                tunnel: None,
                relay_named: Some(RelayAddress::default_hosted()),
            }
        ]
    );
}

#[tokio::test]
async fn spec_ndev_079_the_choice_for_the_accounts_devices_is_saved_and_followed_at_once() {
    let files = files(Some(r#"{"native":{"listenAddress":"127.0.0.1:0"}}"#));
    let linking = linking(files.clone(), true);
    assert_eq!(linking.linking.account_devices(), AccountDevices::Ask);
    for (choice, word) in [
        (AccountDevices::Always, "always"),
        (AccountDevices::Ask, "ask"),
    ] {
        assert_eq!(linking.choose(choice).await, Ok(choice));
        assert_eq!(linking.linking.account_devices(), choice);
        assert_eq!(native(&files).unwrap()["accountDevices"], word);
    }
    assert!(!linking.restart.restarts());
    let subjects = linking.audit.subjects.lock().unwrap().clone();
    assert!(subjects.iter().all(|subject| *subject
        == LinkingSubject::AccountDevices {
            request_id: "request".into()
        }));
    assert_eq!(subjects.len(), 4);
}

#[tokio::test]
async fn spec_ndev_079_the_choice_outlives_linking_turned_off() {
    let files = files(Some(
        r#"{"native":{"listenAddress":"127.0.0.1:0","relay":"127.0.0.1:9","accountDevices":"always"}}"#,
    ));
    let linking = linking(files.clone(), true);
    linking.set(false).await.unwrap();
    let bytes = files.bytes.lock().unwrap().clone().unwrap();
    let document = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(account_devices_of(&document), AccountDevices::Always);
}

#[tokio::test]
async fn spec_ndev_079_always_is_refused_before_linking_was_ever_on() {
    let files = files(Some("{}"));
    let linking = linking(files.clone(), false);
    assert_eq!(
        linking.choose(AccountDevices::Always).await,
        Err(LinkingError::LinkingOff)
    );
    assert_eq!(linking.linking.account_devices(), AccountDevices::Ask);
    assert_eq!(native(&files), None);
}

#[tokio::test]
async fn spec_ndev_079_an_unrecorded_choice_allows_nobody() {
    let files = files(Some(r#"{"native":{"listenAddress":"127.0.0.1:0"}}"#));
    let audit = Audit {
        refuse: Some(|phase| !matches!(phase, LinkingAuditPhase::Requested)),
        ..Audit::default()
    };
    let linking = linking_with(files.clone(), true, audit);
    assert_eq!(
        linking.choose(AccountDevices::Always).await,
        Err(LinkingError::AuditUnavailable)
    );
    assert_eq!(linking.linking.account_devices(), AccountDevices::Ask);
    let bytes = files.bytes.lock().unwrap().clone().unwrap();
    let document = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        account_devices_of(&document),
        AccountDevices::Ask,
        "the next start must not allow either"
    );
    linking.linking.account_devices.set(AccountDevices::Always);
    assert_eq!(
        linking.choose(AccountDevices::Ask).await,
        Err(LinkingError::AuditUnavailable)
    );
    assert_eq!(linking.linking.account_devices(), AccountDevices::Ask);
}

#[tokio::test]
async fn turning_on_restarts_once_the_answer_had_its_grace() {
    let address = format!("127.0.0.1:{}", free_port());
    let files = files(Some(&off_at(&address)));
    let linking = linking(files.clone(), false);
    let started = tokio::time::Instant::now();
    assert_eq!(
        linking.set(true).await.unwrap().applies,
        LinkingApply::Restarting
    );
    assert!(!linking.restart.restarts(), "held until the answer is out");
    tokio::time::timeout(Duration::from_secs(2), linking.restart.requested())
        .await
        .expect("the restart is asked for after the answer's grace");
    assert!(started.elapsed() >= ANSWER_GRACE);
    assert_eq!(
        native(&files),
        Some(serde_json::json!({
            "listenAddress": address,
            "relay": DEFAULT_NATIVE_RELAY,
        }))
    );
    assert_eq!(
        linking.records(),
        [
            LinkingAuditPhase::Requested,
            LinkingAuditPhase::Applied {
                applies: LinkingApply::Restarting,
                written: true,
                moved: None,
                tunnel: None,
                relay_named: Some(RelayAddress::default_hosted()),
            }
        ]
    );
}

#[tokio::test]
async fn off_keeps_the_addresses_and_on_finds_them_again() {
    let address = format!("127.0.0.1:{}", free_port());
    let files = files(Some(&format!(
        r#"{{"native":{{"listenAddress":"{address}","relay":"192.0.2.1:9"}}}}"#
    )));
    let running = linking(files.clone(), true);
    assert_eq!(
        running.set(false).await.unwrap().applies,
        LinkingApply::Restarting
    );
    assert_eq!(
        native(&files),
        Some(serde_json::json!({
            "enabled": false, "listenAddress": address, "relay": "192.0.2.1:9"
        }))
    );
    let bytes = files.bytes.lock().unwrap().clone().unwrap();
    assert!(RuntimeConfig::parse(&bytes).unwrap().native.is_none());
    let stopped = linking(files.clone(), false);
    assert_eq!(
        stopped.set(true).await.unwrap().applies,
        LinkingApply::Restarting
    );
    assert_eq!(
        native(&files),
        Some(serde_json::json!({ "listenAddress": address, "relay": "192.0.2.1:9" }))
    );
}

#[tokio::test]
async fn on_replaces_the_old_loopback_default_and_keeps_any_other_address() {
    let files = files(Some(r#"{"native":{"listenAddress":"127.0.0.1:47650"}}"#));
    let linking = linking(files.clone(), true);
    assert_eq!(
        linking.set(true).await.unwrap().applies,
        LinkingApply::Restarting
    );
    assert_eq!(
        native(&files),
        Some(serde_json::json!({
            "listenAddress": "0.0.0.0:47650",
            "relay": DEFAULT_NATIVE_RELAY,
        }))
    );
    assert_eq!(
        linking.records().last(),
        Some(&LinkingAuditPhase::Applied {
            applies: LinkingApply::Restarting,
            written: true,
            moved: Some(ListenMoved {
                from: SUPERSEDED_NATIVE_LISTEN,
                to: DEFAULT_NATIVE_LISTEN,
            }),
            tunnel: None,
            relay_named: Some(RelayAddress::default_hosted()),
        })
    );
    let files = self::files(Some(&off_at("127.0.0.1:47651")));
    let linking = self::linking(files.clone(), true);
    assert_eq!(
        linking.set(true).await.unwrap().applies,
        LinkingApply::Restarting
    );
    assert_eq!(
        linking.records().last(),
        Some(&LinkingAuditPhase::Applied {
            applies: LinkingApply::Restarting,
            written: true,
            moved: None,
            tunnel: None,
            relay_named: Some(RelayAddress::default_hosted()),
        })
    );
    assert_eq!(
        native(&files),
        Some(serde_json::json!({
            "listenAddress": "127.0.0.1:47651",
            "relay": DEFAULT_NATIVE_RELAY,
        }))
    );
    let files = self::files(Some(
        r#"{"native":{"enabled":false,"listenAddress":"127.0.0.1:47651","relay":null}}"#,
    ));
    let linking = self::linking(files.clone(), true);
    assert_eq!(
        linking.set(true).await.unwrap().applies,
        LinkingApply::Unchanged
    );
    assert_eq!(
        linking.records().last(),
        Some(&LinkingAuditPhase::Applied {
            applies: LinkingApply::Unchanged,
            written: true,
            moved: None,
            tunnel: None,
            relay_named: None,
        })
    );
    assert_eq!(
        native(&files),
        Some(serde_json::json!({
            "listenAddress": "127.0.0.1:47651",
            "relay": null,
        }))
    );
    let bytes = files.bytes.lock().unwrap().clone().unwrap();
    assert_eq!(
        RuntimeConfig::parse(&bytes).unwrap().native.unwrap().relay,
        None
    );
    let files = self::files(Some(r#"{"native":{"listenAddress":"127.0.0.1:47651"}}"#));
    let linking = self::linking(files.clone(), true);
    assert_eq!(
        linking.set(true).await.unwrap().applies,
        LinkingApply::Restarting
    );
    assert_eq!(
        native(&files),
        Some(serde_json::json!({
            "listenAddress": "127.0.0.1:47651",
            "relay": DEFAULT_NATIVE_RELAY,
        }))
    );
}

#[tokio::test]
async fn a_value_the_running_gateway_has_restarts_nothing() {
    let off = r#"{"native":{"enabled":false,"listenAddress":"127.0.0.1:9"}}"#;
    let files = files(Some(off));
    let linking = linking(files.clone(), false);
    assert_eq!(
        linking.set(false).await.unwrap(),
        LinkingChange {
            enabled: false,
            applies: LinkingApply::Unchanged
        }
    );
    assert_eq!(
        files.bytes.lock().unwrap().as_deref(),
        Some(off.as_bytes()),
        "nothing was written"
    );
    tokio::time::sleep(ANSWER_GRACE * 2).await;
    assert!(linking.restart.serving(), "nothing was scheduled");
}

#[tokio::test]
async fn a_change_while_a_restart_is_held_or_the_gateway_stops_is_busy() {
    let address = format!("127.0.0.1:{}", free_port());
    let files = files(Some(&off_at(&address)));
    let linking = linking(files.clone(), false);
    assert_eq!(
        linking.set(true).await.unwrap().applies,
        LinkingApply::Restarting
    );
    assert_eq!(linking.set(false).await, Err(LinkingError::Busy));
    assert_eq!(
        native(&files),
        Some(serde_json::json!({
            "listenAddress": address,
            "relay": DEFAULT_NATIVE_RELAY,
        }))
    );
    assert_eq!(
        linking.records().last(),
        Some(&LinkingAuditPhase::Refused(LinkingError::Busy))
    );

    let stopping = linking_with(files.clone(), true, Audit::default());
    stopping.restart.stop();
    assert_eq!(stopping.set(false).await, Err(LinkingError::Busy));
    assert!(native(&files).unwrap().get("enabled").is_none());
}

#[tokio::test]
async fn an_address_this_machine_cannot_bind_saves_nothing() {
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let written = off_at(&taken.local_addr().unwrap().to_string());
    let files = files(Some(&written));
    let linking = linking(files.clone(), false);
    assert_eq!(linking.set(true).await, Err(LinkingError::AddressInUse));
    assert_eq!(
        files.bytes.lock().unwrap().as_deref(),
        Some(written.as_bytes())
    );
    assert!(linking.restart.serving());
    assert_eq!(
        linking.records(),
        [
            LinkingAuditPhase::Requested,
            LinkingAuditPhase::Refused(LinkingError::AddressInUse)
        ]
    );
}

#[tokio::test]
async fn a_file_that_does_not_parse_or_a_held_lock_is_refused() {
    let broken = files(Some(r#"{"native":{"listenAddress":"localhost:1"}}"#));
    let linking_broken = linking(broken.clone(), false);
    assert_eq!(
        linking_broken.set(true).await,
        Err(LinkingError::Unavailable)
    );
    assert_eq!(
        linking_broken.records().last(),
        Some(&LinkingAuditPhase::Refused(LinkingError::Unavailable))
    );
    let held = Arc::new(Files {
        bytes: Mutex::new(None),
        held: true,
        failing: Default::default(),
    });
    let linking_held = linking(held, false);
    assert_eq!(linking_held.set(true).await, Err(LinkingError::Busy));
    assert_eq!(
        linking_held.records().last(),
        Some(&LinkingAuditPhase::Refused(LinkingError::Busy))
    );
}

#[tokio::test]
async fn a_requested_record_not_kept_changes_nothing() {
    let address = format!("127.0.0.1:{}", free_port());
    let written = off_at(&address);
    let files = files(Some(&written));
    let linking = linking_with(
        files.clone(),
        false,
        Audit {
            refuse: Some(|phase| *phase == LinkingAuditPhase::Requested),
            ..Audit::default()
        },
    );
    assert_eq!(linking.set(true).await, Err(LinkingError::AuditUnavailable));
    assert_eq!(
        files.bytes.lock().unwrap().as_deref(),
        Some(written.as_bytes())
    );
    assert!(linking.restart.serving());
}

#[tokio::test]
async fn an_outcome_not_kept_leaves_the_change_for_the_next_start() {
    let address = format!("127.0.0.1:{}", free_port());
    let files = files(Some(&off_at(&address)));
    let linking = linking_with(
        files.clone(),
        false,
        Audit {
            refuse: Some(|phase| matches!(phase, LinkingAuditPhase::Applied { .. })),
            ..Audit::default()
        },
    );
    assert_eq!(linking.set(true).await, Err(LinkingError::AuditUnavailable));
    assert_eq!(
        native(&files),
        Some(serde_json::json!({
            "listenAddress": address,
            "relay": DEFAULT_NATIVE_RELAY,
        }))
    );
    tokio::time::sleep(ANSWER_GRACE * 2).await;
    assert!(linking.restart.serving(), "nothing restarts unrecorded");
}

#[tokio::test]
async fn the_restart_s_end_is_recorded_with_the_change() {
    let address = format!("127.0.0.1:{}", free_port());
    let files = files(Some(&off_at(&address)));
    let linking = linking(files, false);
    let run = Run::of_work("test");
    run.carry(linking.set(true)).await.unwrap();
    linking.restart.finish(RestartEnd::Exec);
    assert_eq!(
        linking.records().last(),
        Some(&LinkingAuditPhase::Restart(LinkingRestart::Exec))
    );
    assert_eq!(*linking.audit.runs.lock().unwrap(), [run.id(); 3]);
}

#[tokio::test]
async fn a_file_already_on_is_still_bound_before_a_restart() {
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let written = format!(
        r#"{{"native":{{"listenAddress":"{}","relay":"{DEFAULT_NATIVE_RELAY}"}}}}"#,
        taken.local_addr().unwrap()
    );
    let files = files(Some(&written));
    let linking = linking(files.clone(), false);
    assert_eq!(linking.set(true).await, Err(LinkingError::AddressInUse));
    assert!(linking.restart.serving());
    drop(taken);
    let linking = super::tests::linking(files, false);
    assert_eq!(
        linking.set(true).await,
        Ok(LinkingChange {
            enabled: true,
            applies: LinkingApply::Restarting
        })
    );
    assert_eq!(
        linking.records().last(),
        Some(&LinkingAuditPhase::Applied {
            applies: LinkingApply::Restarting,
            written: false,
            moved: None,
            tunnel: None,
            relay_named: None,
        })
    );
}

fn tunnel_linking(
    files: Arc<Files>,
    namespace: &std::path::Path,
    running: Option<TunnelSetting>,
) -> Linking {
    let Linking {
        linking,
        restart,
        audit,
    } = linking(files, true);
    Linking {
        linking: linking.with_tunnel(TunnelFiles::new(namespace), watch::channel(running).1),
        restart,
        audit,
    }
}

fn request(enabled: bool, mode: Option<TunnelMode>) -> TunnelRequest {
    TunnelRequest {
        enabled,
        mode,
        hostname: None,
        token: None,
    }
}

fn address(text: &str) -> nessa_protocol::tunnel::TunnelAddress {
    nessa_protocol::tunnel::TunnelAddress::try_from(text.to_owned()).unwrap()
}

fn linking_on_with_ingress() -> (String, SocketAddr) {
    let ingress: SocketAddr = format!("127.0.0.1:{}", free_port()).parse().unwrap();
    (
        format!(
            r#"{{"native":{{"listenAddress":"0.0.0.0:47650","tunnel":{{"enabled":false,"ingress":"{ingress}"}}}}}}"#
        ),
        ingress,
    )
}

fn tunnel_section(files: &Files) -> Value {
    native(files).unwrap()["tunnel"].clone()
}

#[tokio::test]
async fn a_quick_tunnel_turned_on_is_saved_and_restarts() {
    let namespace = tempfile::tempdir().unwrap();
    let (written, ingress) = linking_on_with_ingress();
    let files = files(Some(&written));
    let linking = tunnel_linking(files.clone(), namespace.path(), None);
    assert_eq!(
        linking
            .linking
            .set_tunnel(caller(), request(true, None))
            .await,
        Ok(TunnelChange {
            enabled: true,
            mode: TunnelMode::Quick,
            applies: LinkingApply::Restarting
        })
    );
    assert_eq!(
        tunnel_section(&files),
        serde_json::json!({ "ingress": ingress.to_string(), "provider": "cloudflare", "mode": "quick" })
    );
    let bytes = files.bytes.lock().unwrap().clone().unwrap();
    assert!(RuntimeConfig::parse(&bytes).is_ok());
    assert!(!linking.restart.serving(), "a restart is held");
    assert_eq!(
        linking.records(),
        [
            LinkingAuditPhase::Requested,
            LinkingAuditPhase::Applied {
                applies: LinkingApply::Restarting,
                written: true,
                moved: None,
                tunnel: Some(Box::new(TunnelReplaced {
                    before: Some(TunnelSnapshot {
                        enabled: false,
                        mode: TunnelMode::Quick,
                        hostname: None,
                        token: None,
                    }),
                    after: TunnelSnapshot {
                        enabled: true,
                        mode: TunnelMode::Quick,
                        hostname: None,
                        token: None,
                    },
                })),
                relay_named: None,
            }
        ]
    );
}

#[tokio::test]
async fn the_tunnel_this_run_serves_saved_again_restarts_nothing() {
    let namespace = tempfile::tempdir().unwrap();
    let (written, ingress) = linking_on_with_ingress();
    let files = files(Some(&written));
    let running = TunnelSetting {
        ingress,
        provider: TunnelProvider::Cloudflare(CloudflareTunnel::Quick),
    };
    let _held = std::net::TcpListener::bind(ingress).unwrap();
    let linking = tunnel_linking(files.clone(), namespace.path(), Some(running));
    let change = linking
        .linking
        .set_tunnel(caller(), request(true, Some(TunnelMode::Quick)))
        .await
        .unwrap();
    assert_eq!(change.applies, LinkingApply::Unchanged);
    assert!(linking.restart.serving());
}

#[tokio::test]
async fn the_same_tunnel_saved_after_its_ingress_failed_is_tried_again() {
    let namespace = tempfile::tempdir().unwrap();
    let (written, ingress) = linking_on_with_ingress();
    let files = files(Some(&written));
    let (running, serves) = watch::channel(Some(TunnelSetting {
        ingress,
        provider: TunnelProvider::Cloudflare(CloudflareTunnel::Quick),
    }));
    let Linking {
        linking, restart, ..
    } = linking(files.clone(), true);
    let linking = linking.with_tunnel(TunnelFiles::new(namespace.path()), serves);
    running.send_replace(None);
    let change = linking
        .set_tunnel(caller(), request(true, Some(TunnelMode::Quick)))
        .await
        .unwrap();
    assert_eq!(change.applies, LinkingApply::Restarting);
    assert!(!restart.serving(), "a restart is held");
}

#[tokio::test]
async fn the_tunnel_needs_linking_on() {
    let namespace = tempfile::tempdir().unwrap();
    let files = files(Some(&off_at("0.0.0.0:47650")));
    let linking = tunnel_linking(files.clone(), namespace.path(), None);
    assert_eq!(
        linking
            .linking
            .set_tunnel(caller(), request(true, None))
            .await,
        Err(LinkingError::LinkingOff)
    );
    assert_eq!(native(&files).unwrap().get("tunnel"), None, "nothing saved");
    assert_eq!(
        linking.records(),
        [
            LinkingAuditPhase::Requested,
            LinkingAuditPhase::Refused(LinkingError::LinkingOff)
        ]
    );
}

#[tokio::test]
async fn a_named_tunnel_needs_a_hostname_and_a_token_and_keeps_its_token_private() {
    use std::os::unix::fs::PermissionsExt;
    let namespace = tempfile::tempdir().unwrap();
    let (written, _) = linking_on_with_ingress();
    let files = files(Some(&written));
    let linking = tunnel_linking(files.clone(), namespace.path(), None);
    let named = TunnelRequest {
        hostname: Some(address("https://gateway.example.com")),
        ..request(true, Some(TunnelMode::Named))
    };
    assert_eq!(
        linking.linking.set_tunnel(caller(), named.clone()).await,
        Err(LinkingError::TunnelIncomplete),
        "no token given or saved"
    );
    let token = TunnelToken::new("eyJ0b2tlbiI6InNlY3JldCJ9".into()).unwrap();
    let change = linking
        .linking
        .set_tunnel(
            caller(),
            TunnelRequest {
                token: Some(token.clone()),
                ..named
            },
        )
        .await
        .unwrap();
    assert_eq!(change.mode, TunnelMode::Named);
    let section = tunnel_section(&files);
    assert_eq!(section["hostname"], "https://gateway.example.com");
    let config = String::from_utf8(files.bytes.lock().unwrap().clone().unwrap()).unwrap();
    assert!(!config.contains("secret") && !config.contains(token.expose()));
    let kept = TunnelFiles::new(namespace.path());
    assert_eq!(kept.read_token().unwrap(), Some(token));
    let mode = std::fs::metadata(kept.token_path())
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o077, 0);
}

#[tokio::test]
async fn a_rotated_token_is_kept_in_the_audit_by_fingerprint_only() {
    let namespace = tempfile::tempdir().unwrap();
    let (written, _) = linking_on_with_ingress();
    let files = files(Some(&written));
    let first = TunnelToken::new("first-secret".into()).unwrap();
    let second = TunnelToken::new("second-secret".into()).unwrap();
    tunnel_linking(files.clone(), namespace.path(), None)
        .linking
        .set_tunnel(
            caller(),
            TunnelRequest {
                hostname: Some(address("https://gateway.example.com")),
                token: Some(first.clone()),
                ..request(true, Some(TunnelMode::Named))
            },
        )
        .await
        .unwrap();
    let linking = tunnel_linking(files.clone(), namespace.path(), None);
    linking
        .linking
        .set_tunnel(
            caller(),
            TunnelRequest {
                token: Some(second.clone()),
                ..request(true, None)
            },
        )
        .await
        .unwrap();
    let named = |token: &TunnelToken| TunnelSnapshot {
        enabled: true,
        mode: TunnelMode::Named,
        hostname: Some("https://gateway.example.com".into()),
        token: Some(token.fingerprint()),
    };
    assert_eq!(
        linking.records().last(),
        Some(&LinkingAuditPhase::Applied {
            applies: LinkingApply::Restarting,
            written: false,
            moved: None,
            tunnel: Some(Box::new(TunnelReplaced {
                before: Some(named(&first)),
                after: named(&second),
            })),
            relay_named: None,
        })
    );
    assert_ne!(first.fingerprint(), second.fingerprint());
    assert!(!first.fingerprint().contains("secret"));
}

#[tokio::test]
async fn a_section_that_cannot_be_saved_puts_the_earlier_token_back() {
    let namespace = tempfile::tempdir().unwrap();
    let (written, _) = linking_on_with_ingress();
    let files = files(Some(&written));
    let first = TunnelToken::new("first".into()).unwrap();
    tunnel_linking(files.clone(), namespace.path(), None)
        .linking
        .set_tunnel(
            caller(),
            TunnelRequest {
                hostname: Some(address("https://old.example.com")),
                token: Some(first.clone()),
                ..request(true, Some(TunnelMode::Named))
            },
        )
        .await
        .unwrap();
    let saved = files.bytes.lock().unwrap().clone();
    files
        .failing
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let linking = tunnel_linking(files.clone(), namespace.path(), None);
    assert_eq!(
        linking
            .linking
            .set_tunnel(
                caller(),
                TunnelRequest {
                    hostname: Some(address("https://new.example.com")),
                    token: Some(TunnelToken::new("second".into()).unwrap()),
                    ..request(true, None)
                },
            )
            .await,
        Err(LinkingError::Unavailable)
    );
    assert_eq!(
        *files.bytes.lock().unwrap(),
        saved,
        "the section is as it was"
    );
    assert_eq!(
        TunnelFiles::new(namespace.path()).read_token().unwrap(),
        Some(first),
        "and so is its token"
    );
}

#[tokio::test]
async fn the_saved_tunnel_reads_back_without_its_token_and_off_keeps_it() {
    let namespace = tempfile::tempdir().unwrap();
    let (written, ingress) = linking_on_with_ingress();
    let files = files(Some(&written));
    let linking = tunnel_linking(files.clone(), namespace.path(), None);
    linking
        .linking
        .set_tunnel(
            caller(),
            TunnelRequest {
                hostname: Some(address("https://gateway.example.com")),
                token: Some(TunnelToken::new("token".into()).unwrap()),
                ..request(true, Some(TunnelMode::Named))
            },
        )
        .await
        .unwrap();
    let linking = tunnel_linking(files.clone(), namespace.path(), None);
    linking
        .linking
        .set_tunnel(caller(), request(false, None))
        .await
        .unwrap();
    assert_eq!(
        linking.linking.tunnel().await,
        Ok(SavedTunnel {
            enabled: false,
            mode: TunnelMode::Named,
            hostname: Some(address("https://gateway.example.com")),
            has_token: true,
            ingress,
        })
    );
    assert_eq!(tunnel_section(&files)["enabled"], false);
}

#[tokio::test]
async fn a_token_that_cannot_be_read_is_taken_as_none_and_saved_over() {
    use std::os::unix::fs::PermissionsExt;
    let namespace = tempfile::tempdir().unwrap();
    let (written, _) = linking_on_with_ingress();
    let files = files(Some(&written));
    let kept = TunnelFiles::new(namespace.path());
    kept.write_token(&TunnelToken::new("old".into()).unwrap())
        .unwrap();
    std::fs::set_permissions(kept.token_path(), std::fs::Permissions::from_mode(0o644)).unwrap();
    let linking = tunnel_linking(files.clone(), namespace.path(), None);
    assert!(!linking.linking.tunnel().await.unwrap().has_token);
    assert_eq!(
        linking
            .linking
            .set_tunnel(
                caller(),
                TunnelRequest {
                    hostname: Some(address("https://gateway.example.com")),
                    ..request(true, Some(TunnelMode::Named))
                },
            )
            .await
            .map(|_| ()),
        Err(LinkingError::TunnelIncomplete),
        "a token it cannot read is no token"
    );
    let token = TunnelToken::new("new".into()).unwrap();
    linking
        .linking
        .set_tunnel(
            caller(),
            TunnelRequest {
                hostname: Some(address("https://gateway.example.com")),
                token: Some(token.clone()),
                ..request(true, Some(TunnelMode::Named))
            },
        )
        .await
        .unwrap();
    assert_eq!(kept.read_token().unwrap(), Some(token));
}

#[tokio::test]
async fn a_named_tunnel_turned_off_still_needs_its_hostname() {
    let namespace = tempfile::tempdir().unwrap();
    let (written, _) = linking_on_with_ingress();
    let files = files(Some(&written));
    let linking = tunnel_linking(files.clone(), namespace.path(), None);
    assert_eq!(
        linking
            .linking
            .set_tunnel(
                caller(),
                TunnelRequest {
                    token: Some(TunnelToken::new("token".into()).unwrap()),
                    ..request(false, Some(TunnelMode::Named))
                },
            )
            .await
            .map(|_| ()),
        Err(LinkingError::TunnelIncomplete)
    );
    assert!(TunnelFiles::new(namespace.path())
        .read_token()
        .unwrap()
        .is_none());
}

#[tokio::test]
async fn an_ingress_this_machine_cannot_bind_is_refused_before_saving() {
    let namespace = tempfile::tempdir().unwrap();
    let (written, ingress) = linking_on_with_ingress();
    let _taken = std::net::TcpListener::bind(ingress).unwrap();
    let files = files(Some(&written));
    let linking = tunnel_linking(files.clone(), namespace.path(), None);
    assert_eq!(
        linking
            .linking
            .set_tunnel(caller(), request(true, None))
            .await,
        Err(LinkingError::AddressInUse)
    );
    assert_eq!(tunnel_section(&files)["enabled"], false, "nothing saved");
}

#[tokio::test]
async fn off_with_no_tunnel_saved_writes_nothing() {
    let namespace = tempfile::tempdir().unwrap();
    let files = files(Some(r#"{"native":{"listenAddress":"0.0.0.0:47650"}}"#));
    let linking = tunnel_linking(files.clone(), namespace.path(), None);
    let change = linking
        .linking
        .set_tunnel(caller(), request(false, None))
        .await
        .unwrap();
    assert_eq!(change.applies, LinkingApply::Unchanged);
    assert_eq!(native(&files).unwrap().get("tunnel"), None);
}
