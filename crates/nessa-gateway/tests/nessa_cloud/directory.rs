use std::sync::{atomic::Ordering, Arc, Mutex as StdMutex};

use nessa_protocol::nessa_cloud::devices::DeviceKind;

use super::directory_support::{
    account_key, cloud, Call, Cloud, Devices, Listings, Named, Signer, NOW_MS, USER,
};
use crate::nessa_cloud::{
    application::{CloudAuditEvent, CloudCaller, CloudConnectionWatcher, CloudDeparture},
    directory::{
        application::{DevicesError, DirectoryInputs, NessaCloudDirectory, REMOVE_ATTEMPTS},
        domain::{
            needs_put, next_seq, DirectoryRecord, DirectoryState, NotListedReason, FAILED_RETRY_MS,
            LISTING_REFRESH_MS,
        },
    },
};

struct Fixture {
    cloud: Cloud,
    devices: Arc<Devices>,
    listings: Arc<Listings>,
    name: Arc<Named>,
    directory: Arc<NessaCloudDirectory>,
}

fn fixture(signed_in: bool, linking: bool, relay: Option<&str>) -> Fixture {
    let cloud = cloud(signed_in.then_some(USER));
    let devices = Arc::new(Devices::default());
    *devices.watched.lock().unwrap() = Some(cloud.store.clone());
    let listings = Arc::new(Listings::default());
    let name = Arc::new(Named(StdMutex::new(Some("Ada’s MacBook Pro".into()))));
    let directory = Arc::new(NessaCloudDirectory::new(DirectoryInputs {
        connections: cloud.held(),
        store: listings.clone(),
        client: devices.clone(),
        signer: Some(Arc::new(Signer::new())),
        linking,
        relay: relay.map(str::to_owned),
        machine: name.clone(),
        platform: "macos",
        devices_url: "https://devices.nessa.page".into(),
        audit: cloud.audit.clone(),
        clock: cloud.clock.clone(),
    }));
    let departure: Arc<dyn CloudDeparture> = directory.clone();
    cloud.connections.add_departure(Arc::downgrade(&departure));
    Fixture {
        cloud,
        devices,
        listings,
        name,
        directory,
    }
}

fn listed() -> Fixture {
    fixture(true, true, Some("relay.nessalabs.ai:443"))
}

fn owner() -> CloudCaller {
    CloudCaller {
        organization_id: "org".into(),
        principal_id: "owner".into(),
        credential_id: "credential".into(),
    }
}

#[test]
fn spec_ndev_043_sequence_and_refresh_decisions() {
    let last = DirectoryRecord {
        seq: NOW_MS + 5,
        digest: [1; 32],
        listed_at_ms: NOW_MS,
    };
    assert_eq!(next_seq(NOW_MS, None), NOW_MS);
    assert_eq!(next_seq(NOW_MS, Some(&last)), NOW_MS + 6);
    assert_eq!(next_seq(NOW_MS + 10, Some(&last)), NOW_MS + 10);
    assert!(needs_put(None, &[1; 32], NOW_MS));
    assert!(!needs_put(
        Some(&last),
        &[1; 32],
        NOW_MS + LISTING_REFRESH_MS - 1
    ));
    assert!(needs_put(
        Some(&last),
        &[1; 32],
        NOW_MS + LISTING_REFRESH_MS
    ));
    assert!(needs_put(Some(&last), &[2; 32], NOW_MS));
}

#[tokio::test]
async fn spec_ndev_044_signed_out_the_directory_sends_nothing() {
    let f = fixture(false, true, Some("relay.nessalabs.ai:443"));
    f.directory.reconcile().await;
    f.directory.connection_changed();
    f.directory.reconcile().await;
    f.cloud.connections.disconnect(owner()).await.unwrap();
    f.cloud.access.0.store(0, Ordering::SeqCst);
    f.directory.reconcile().await;
    assert!(f.devices.calls().is_empty());
    assert!(f.cloud.audit.events().is_empty());
    assert_eq!(
        f.directory.state(),
        DirectoryState::NotListed(NotListedReason::Pending)
    );
}

#[tokio::test]
async fn spec_ndev_045_a_signed_in_gateway_lists_a_doubly_signed_record_once() {
    let f = listed();
    f.directory.reconcile().await;
    let puts = f.devices.puts();
    assert_eq!(puts.len(), 1);
    let record = &puts[0];
    assert_eq!(record.kind, DeviceKind::Gateway);
    assert_eq!(record.user_id, USER);
    assert_eq!(record.seq, NOW_MS);
    assert_eq!(record.issued_at_ms, NOW_MS);
    assert_eq!(record.name, "Ada’s MacBook Pro");
    assert_eq!(record.platform, "macos");
    assert_eq!(record.relay.as_deref(), Some("relay.nessalabs.ai:443"));
    assert_eq!(record.native_key, Some(Signer::new().0.public_key()));
    record.validate().unwrap();
    let Call::Put {
        native_signature,
        token,
        ..
    } = &f.devices.calls()[0]
    else {
        panic!("a PUT");
    };
    assert!(record.verify_native_signature(native_signature));
    assert_eq!(token, "admission.token");
    assert_eq!(
        record.account_key,
        <[u8; 32]>::try_from(ring::signature::KeyPair::public_key(&account_key()).as_ref())
            .unwrap()
    );
    assert_eq!(
        f.directory.state(),
        DirectoryState::Listed {
            seq: NOW_MS,
            at_ms: NOW_MS
        }
    );
    assert_eq!(
        f.cloud.audit.events(),
        vec![CloudAuditEvent::DirectoryListed { seq: NOW_MS }]
    );
    assert_eq!(f.listings.entries.lock().unwrap()[&7].seq, NOW_MS);
    f.cloud.clock.set(NOW_MS + 1_000);
    f.directory.reconcile().await;
    assert_eq!(f.devices.puts().len(), 1);
    *f.name.0.lock().unwrap() = Some("Ada’s Mac".into());
    f.directory.reconcile().await;
    assert_eq!(f.devices.puts()[1].seq, NOW_MS + 1_000);
    f.cloud.clock.set(NOW_MS + 1_000 + LISTING_REFRESH_MS);
    f.directory.reconcile().await;
    assert_eq!(f.devices.puts().len(), 3);
}

#[tokio::test]
async fn spec_ndev_046_a_stale_sequence_is_retried_after_the_current_one() {
    let f = listed();
    f.devices
        .put_answers
        .lock()
        .unwrap()
        .push(Err(DevicesError::StaleSeq {
            current: NOW_MS + 50,
        }));
    f.directory.reconcile().await;
    let puts = f.devices.puts();
    assert_eq!(
        puts.iter().map(|record| record.seq).collect::<Vec<_>>(),
        vec![NOW_MS, NOW_MS + 51]
    );
    assert_eq!(
        f.directory.state(),
        DirectoryState::Listed {
            seq: NOW_MS + 51,
            at_ms: NOW_MS
        }
    );
}

#[tokio::test]
async fn spec_ndev_047_linking_off_or_no_relay_is_not_listed_and_withdraws_a_listing() {
    let f = fixture(true, false, Some("relay.nessalabs.ai:443"));
    f.directory.reconcile().await;
    assert!(f.devices.calls().is_empty());
    assert_eq!(
        f.directory.state(),
        DirectoryState::NotListed(NotListedReason::LinkingOff)
    );
    let f = fixture(true, true, None);
    f.listings.entries.lock().unwrap().insert(
        7,
        DirectoryRecord {
            seq: NOW_MS - 1,
            digest: [0; 32],
            listed_at_ms: NOW_MS - 1,
        },
    );
    f.directory.reconcile().await;
    assert!(matches!(
        f.devices.calls().as_slice(),
        [Call::Delete { .. }]
    ));
    assert!(f.listings.entries.lock().unwrap().is_empty());
    assert_eq!(
        f.directory.state(),
        DirectoryState::NotListed(NotListedReason::NoRelay)
    );
    assert_eq!(
        f.cloud.audit.events(),
        vec![CloudAuditEvent::DirectoryRemoved]
    );
}

#[tokio::test]
async fn spec_ndev_048_sign_out_removes_the_record_before_the_vault_forgets() {
    let f = listed();
    f.directory.reconcile().await;
    f.cloud.connections.disconnect(owner()).await.unwrap();
    assert_eq!(
        f.devices.calls().last(),
        Some(&Call::Delete {
            token: "admission.token".into(),
            connection_still_stored: true,
        })
    );
    assert!(f.cloud.store.entries.lock().unwrap().is_empty());
    assert!(f.listings.entries.lock().unwrap().is_empty());
    let records = f.cloud.audit.records.lock().unwrap().clone();
    let events: Vec<_> = records.iter().map(|record| record.event.clone()).collect();
    assert!(matches!(
        events.as_slice(),
        [
            CloudAuditEvent::DirectoryListed { .. },
            CloudAuditEvent::DisconnectRequested { .. },
            CloudAuditEvent::DirectoryRemoved,
            CloudAuditEvent::Disconnected,
        ]
    ));
    assert_eq!(records[2].caller, owner());
    let calls = f.devices.calls().len();
    f.directory.reconcile().await;
    assert_eq!(f.devices.calls().len(), calls);
}

#[tokio::test]
async fn spec_keyrun_014_nothing_is_listed_once_signing_out_has_begun() {
    let f = listed();
    f.cloud.signed_in.ends().await;
    f.directory.reconcile().await;
    assert!(f.devices.calls().is_empty());
    f.cloud.signed_in.changes();
    f.directory.reconcile().await;
    assert_eq!(f.devices.puts().len(), 1);
}

#[tokio::test]
async fn spec_ndev_049_a_failed_removal_is_audited_and_sign_out_completes() {
    let f = listed();
    f.devices.delete_fails.store(true, Ordering::SeqCst);
    f.cloud.connections.disconnect(owner()).await.unwrap();
    let deletes = f
        .devices
        .calls()
        .into_iter()
        .filter(|call| matches!(call, Call::Delete { .. }))
        .count();
    assert_eq!(deletes, REMOVE_ATTEMPTS);
    assert!(f.cloud.store.entries.lock().unwrap().is_empty());
    assert!(f
        .cloud
        .audit
        .events()
        .contains(&CloudAuditEvent::DirectoryRemoveFailed { cause: "offline" }));
}

#[tokio::test]
async fn spec_ndev_050_a_failed_listing_is_audited_and_retried_after_ten_minutes() {
    let f = listed();
    f.devices
        .put_answers
        .lock()
        .unwrap()
        .push(Err(DevicesError::Refused("max_devices_reached")));
    f.directory.reconcile().await;
    assert_eq!(
        f.directory.state(),
        DirectoryState::NotListed(NotListedReason::Failed)
    );
    assert_eq!(
        f.cloud.audit.events(),
        vec![CloudAuditEvent::DirectoryListFailed {
            cause: "max_devices_reached"
        }]
    );
    f.cloud.clock.set(NOW_MS + FAILED_RETRY_MS - 1);
    f.directory.reconcile().await;
    assert_eq!(f.devices.puts().len(), 1);
    f.cloud.clock.set(NOW_MS + FAILED_RETRY_MS);
    f.directory.reconcile().await;
    assert_eq!(f.devices.puts().len(), 2);
    assert!(matches!(f.directory.state(), DirectoryState::Listed { .. }));
}

#[tokio::test]
async fn spec_ndev_051_an_unaudited_listing_is_not_remembered() {
    let f = listed();
    f.cloud.audit.fail.store(true, Ordering::SeqCst);
    f.directory.reconcile().await;
    assert_eq!(f.devices.puts().len(), 1);
    assert!(f.listings.entries.lock().unwrap().is_empty());
    assert_eq!(
        f.directory.state(),
        DirectoryState::NotListed(NotListedReason::Failed)
    );
}

#[tokio::test]
async fn spec_ndev_052_the_devices_client_signs_each_request_with_the_gateway_key() {
    use crate::nessa_cloud::{
        directory::{application::DevicesControlClient, infrastructure::SignedDevicesHttpClient},
        domain::AdmissionToken,
        infrastructure::CloudGatewayIdentity,
    };
    use axum::{
        body::Bytes,
        extract::State,
        http::{HeaderMap, Method, StatusCode},
        response::IntoResponse,
        routing::put,
        Json, Router,
    };
    use nessa_protocol::nessa_cloud::devices::{request_message, DeviceRecordBody};
    use serde_json::json;
    type Seen = Arc<StdMutex<Vec<(Method, HeaderMap, Bytes)>>>;
    async fn answer(
        State(seen): State<Seen>,
        method: Method,
        headers: HeaderMap,
        body: Bytes,
    ) -> axum::response::Response {
        let first = seen.lock().unwrap().is_empty();
        seen.lock().unwrap().push((method.clone(), headers, body));
        match (method, first) {
            (Method::PUT, true) => (
                StatusCode::CONFLICT,
                Json(json!({"ok": false, "code": "stale_seq", "error": "stale", "currentSeq": 9})),
            )
                .into_response(),
            (Method::PUT, false) => {
                Json(json!({"ok": true, "seq": 10, "expiresAt": 1})).into_response()
            }
            _ => StatusCode::NO_CONTENT.into_response(),
        }
    }
    let seen: Seen = Arc::default();
    let app = Router::new()
        .route("/v1/devices/self", put(answer).delete(answer))
        .with_state(seen.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let f = listed();
    let identity = Arc::new(CloudGatewayIdentity::from_seed(&[0x24; 32]).unwrap());
    let client = SignedDevicesHttpClient::new(identity.clone(), f.cloud.clock.clone()).unwrap();
    let token = AdmissionToken::new("admission.token".into()).unwrap();
    f.directory.reconcile().await;
    let record = f.devices.puts()[0].clone();
    let Call::Put {
        native_signature, ..
    } = f.devices.calls()[0].clone()
    else {
        panic!("a PUT");
    };
    assert_eq!(
        client
            .put_record(&base, &token, &record, &native_signature)
            .await,
        Err(DevicesError::StaleSeq { current: 9 })
    );
    assert_eq!(
        client
            .put_record(&base, &token, &record, &native_signature)
            .await,
        Ok(10)
    );
    client.delete_record(&base, &token).await.unwrap();
    let seen = seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 3);
    for (method, headers, body) in &seen {
        let header = |name: &str| headers.get(name).unwrap().to_str().unwrap().to_owned();
        assert_eq!(header("authorization"), "Bearer admission.token");
        assert_eq!(header("x-nessa-device-kind"), "gateway");
        assert_eq!(header("x-nessa-key"), identity.public_key().to_hex());
        let message = request_message(
            method.as_str(),
            "/v1/devices/self",
            header("x-nessa-timestamp").parse().unwrap(),
            &header("x-nessa-nonce"),
            body,
        );
        let signature = hex::decode(header("x-nessa-signature")).unwrap();
        ring::signature::UnparsedPublicKey::new(
            &ring::signature::ED25519,
            identity.public_key().as_bytes(),
        )
        .verify(&message, &signature)
        .unwrap();
    }
    let body: DeviceRecordBody = serde_json::from_slice(&seen[0].2).unwrap();
    let account_signature: [u8; 64] = hex::decode(&body.account_signature)
        .unwrap()
        .try_into()
        .unwrap();
    assert!(record.verify_account_signature(&account_signature));
    assert_eq!(body.native_signature, Some(hex::encode(native_signature)));
    assert!(seen[2].2.is_empty());
}

#[tokio::test]
async fn spec_keyrun_009_only_names_the_device_signed_are_shown() {
    use crate::nessa_cloud::{
        account_key::{
            application::{DeviceNames, NamedDevice, NamedKind},
            infrastructure::SignedDeviceNames,
        },
        directory::infrastructure::SignedDevicesHttpClient,
        directory_support::{connection, Time},
        infrastructure::CloudGatewayIdentity,
    };
    use axum::{extract::State, http::HeaderMap, http::Uri, routing::get, Json, Router};
    use nessa_protocol::nessa_cloud::devices::{
        request_message, DeviceKind, DeviceRecord, ListDevicesResponse, ListedDevice,
    };
    type Answered = (ListDevicesResponse, StdMutex<Vec<(Uri, HeaderMap)>>);

    let identity = Arc::new(CloudGatewayIdentity::from_seed(&[0x24; 32]).unwrap());
    let listed = |user: &str, platform: &str, shown: &str| {
        let record = DeviceRecord {
            kind: DeviceKind::Gateway,
            user_id: user.into(),
            account_key: *identity.public_key().as_bytes(),
            native_key: Some([7; 32]),
            seq: 1,
            issued_at_ms: NOW_MS,
            name: "Studio".into(),
            platform: platform.into(),
            relay: Some("relay.nessalabs.ai:443".into()),
        };
        ListedDevice {
            kind: record.kind,
            account_key: hex::encode(record.account_key),
            native_key: Some(hex::encode([7; 32])),
            seq: record.seq,
            issued_at_ms: record.issued_at_ms,
            name: shown.into(),
            platform: record.platform.clone(),
            relay: record.relay.clone(),
            account_signature: hex::encode(identity.sign(&record.message().unwrap())),
            native_signature: None,
            attestation: "admission.token".into(),
            updated_at: 1,
        }
    };
    let devices = vec![
        listed(USER, "linux", "Studio"),
        listed(USER, "linux", "Renamed by the service"),
        listed("user_other", "linux", "Studio"),
        listed(USER, "plan9", "Studio"),
    ];
    let answered: Arc<Answered> = Arc::new((
        ListDevicesResponse { ok: true, devices },
        StdMutex::default(),
    ));
    let app = Router::new()
        .route(
            "/v1/devices",
            get(
                |State(to): State<Arc<Answered>>, uri: Uri, headers: HeaderMap| async move {
                    to.1.lock().unwrap().push((uri, headers));
                    Json(to.0.clone())
                },
            ),
        )
        .with_state(answered.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let clock = Time::at(NOW_MS);
    let names = SignedDeviceNames {
        client: Arc::new(SignedDevicesHttpClient::new(identity.clone(), clock).unwrap()),
        devices_url: base,
    };
    let studio = NamedDevice {
        device: identity.public_key().device_id(),
        name: "Studio".into(),
        kind: NamedKind::Server,
    };
    assert_eq!(names.list(&connection(USER)).await, Ok(vec![studio]));
    let (uri, headers) = answered.1.lock().unwrap()[0].clone();
    let header = |name: &str| headers.get(name).unwrap().to_str().unwrap().to_owned();
    assert_eq!(uri.to_string(), "/v1/devices?kind=gateway");
    let message = request_message(
        "GET",
        "/v1/devices?kind=gateway",
        header("x-nessa-timestamp").parse().unwrap(),
        &header("x-nessa-nonce"),
        b"",
    );
    ring::signature::UnparsedPublicKey::new(
        &ring::signature::ED25519,
        identity.public_key().as_bytes(),
    )
    .verify(&message, &hex::decode(header("x-nessa-signature")).unwrap())
    .unwrap();
}
