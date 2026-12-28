use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use nessa_contract_machines::events::REMOTE_GATEWAYS_LIST_CHANGED;
use nessa_contract_machines::methods::{
    RemoteGatewaysAdd, RemoteGatewaysGetCredential, RemoteGatewaysList, RemoteGatewaysRemove,
};
use nessa_gateway_frame::testing::{
    ask, owner, owner_on, person, Happened, Said, StandInConnection,
};
use nessa_gateway_frame::{ConnectionIds, OnConnection};
use nessa_gateway_machines::remote_gateways::application::{
    AuditUnavailable, RemoteAudit, RemoteGateways, RemotePorts, RemoteRecord, RemoteStore,
    StoreFailure,
};
use nessa_gateway_machines::remote_gateways::domain::RemoteList as Kept;
use nessa_gateway_machines::KeptRemotesArea;
use serde_json::{json, Value};

#[derive(Default)]
struct Store {
    list: Mutex<Kept>,
    unread: Mutex<Option<StoreFailure>>,
    unsaved: Mutex<Option<StoreFailure>>,
}

impl RemoteStore for Store {
    fn load(&self) -> Result<Kept, StoreFailure> {
        match *self.unread.lock().unwrap() {
            Some(failure) => Err(failure),
            None => Ok(self.list.lock().unwrap().clone()),
        }
    }

    fn save(&self, list: &Kept) -> Result<(), StoreFailure> {
        if let Some(failure) = *self.unsaved.lock().unwrap() {
            return Err(failure);
        }
        *self.list.lock().unwrap() = list.clone();
        Ok(())
    }
}

#[derive(Default)]
struct Ports {
    taken: AtomicBool,
}

impl RemotePorts for Ports {
    fn free(&self, _: &[u16]) -> Option<u16> {
        (!self.taken.load(Ordering::SeqCst)).then_some(4100)
    }
}

#[derive(Default)]
struct Audit {
    down: AtomicBool,
    records: Mutex<Vec<RemoteRecord>>,
}

impl RemoteAudit for Audit {
    fn record(&self, record: &RemoteRecord) -> Result<(), AuditUnavailable> {
        if self.down.load(Ordering::SeqCst) {
            return Err(AuditUnavailable);
        }
        self.records.lock().unwrap().push(record.clone());
        Ok(())
    }
}

#[derive(Default)]
struct Here {
    store: Arc<Store>,
    ports: Arc<Ports>,
    audit: Arc<Audit>,
}

impl Here {
    fn area(&self) -> Arc<KeptRemotesArea> {
        KeptRemotesArea::new(Arc::new(RemoteGateways::new(
            self.store.clone(),
            self.ports.clone(),
            self.audit.clone(),
            Arc::new(|| 100),
            Arc::new(|| "id0".to_owned()),
        )))
    }
}

const GATEWAY: &str = "11111111-1111-4111-8111-111111111111";
const OTHER: &str = "22222222-2222-4222-8222-222222222222";

fn added(gateway: &str) -> Value {
    under("box", gateway)
}

fn under(alias: &str, gateway: &str) -> Value {
    json!({
        "sshAlias": alias,
        "gatewayId": gateway,
        "buildVersion": "0.2.2",
        "credential": "secret",
    })
}

fn nothing(code: &'static str) -> Said {
    (Happened::Nothing, code, None)
}

fn unknown(code: &'static str) -> Said {
    (Happened::Unknown, code, None)
}

#[tokio::test]
async fn a_gateway_is_added_listed_read_and_removed_in_the_callers_name() {
    let here = Here::default();
    let area = here.area();
    let ada = owner(person("ada", "acme"));
    let told = json!({
        "remoteGatewayId": "id0",
        "sshAlias": "box",
        "gatewayId": GATEWAY,
        "buildVersion": "0.2.2",
        "localPort": 4100,
        "addedAtSeconds": 100,
    });
    let answer = ask::<RemoteGatewaysAdd>(area.as_ref(), &ada, added(GATEWAY)).await;
    assert_eq!(answer.unwrap(), told);
    let listed = ask::<RemoteGatewaysList>(area.as_ref(), &ada, json!({}))
        .await
        .unwrap();
    assert_eq!(listed, json!({"items": [told]}));
    let credential =
        ask::<RemoteGatewaysGetCredential>(area.as_ref(), &ada, json!({"remoteGatewayId": "id0"}))
            .await;
    assert_eq!(
        credential.unwrap(),
        json!({"remoteGatewayId": "id0", "credential": "secret"})
    );
    let removed =
        ask::<RemoteGatewaysRemove>(area.as_ref(), &ada, json!({"remoteGatewayId": "id0"})).await;
    assert_eq!(removed.unwrap(), told);
    let records = here.audit.records.lock().unwrap();
    assert!(!records.is_empty());
    for record in records.iter() {
        assert_eq!(record.caller.principal_id, "ada");
        assert_eq!(record.caller.organization_id, "acme");
        assert_eq!(record.caller.credential_id, "credential-ada");
    }
}

#[tokio::test]
async fn what_can_not_be_a_gateway_is_refused_before_it_is_recorded() {
    let here = Here::default();
    let area = here.area();
    let ada = owner(person("ada", "acme"));
    for (field, wrong) in [
        ("sshAlias", json!("-oProxyCommand=x")),
        ("gatewayId", json!("not a gateway")),
        ("buildVersion", json!("")),
        ("credential", json!("two\nlines")),
        ("credential", json!("s".repeat(16385))),
    ] {
        let mut params = added(GATEWAY);
        params[field] = wrong;
        let refused = ask::<RemoteGatewaysAdd>(area.as_ref(), &ada, params)
            .await
            .unwrap_err();
        assert_eq!(refused, nothing("invalid_request"), "{field}");
    }
    assert!(here.audit.records.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_refused_change_says_that_nothing_happened() {
    let here = Here::default();
    let area = here.area();
    let ada = owner(person("ada", "acme"));
    here.audit.down.store(true, Ordering::SeqCst);
    let unrecorded = ask::<RemoteGatewaysAdd>(area.as_ref(), &ada, added(GATEWAY)).await;
    assert_eq!(unrecorded.unwrap_err(), nothing("audit_unavailable"));
    here.audit.down.store(false, Ordering::SeqCst);
    here.ports.taken.store(true, Ordering::SeqCst);
    let no_port = ask::<RemoteGatewaysAdd>(area.as_ref(), &ada, added(GATEWAY)).await;
    assert_eq!(no_port.unwrap_err(), nothing("remote_no_port"));
    here.ports.taken.store(false, Ordering::SeqCst);
    let missing =
        ask::<RemoteGatewaysRemove>(area.as_ref(), &ada, json!({"remoteGatewayId": "id9"})).await;
    assert_eq!(missing.unwrap_err(), nothing("remote_not_found"));
    let unread =
        ask::<RemoteGatewaysGetCredential>(area.as_ref(), &ada, json!({"remoteGatewayId": "id9"}))
            .await;
    assert_eq!(unread.unwrap_err(), nothing("remote_not_found"));
    ask::<RemoteGatewaysAdd>(area.as_ref(), &ada, added(GATEWAY))
        .await
        .unwrap();
    let twice = ask::<RemoteGatewaysAdd>(area.as_ref(), &ada, under("shed", GATEWAY)).await;
    assert_eq!(twice.unwrap_err(), nothing("remote_exists"));
    let other = ask::<RemoteGatewaysAdd>(area.as_ref(), &ada, added(OTHER)).await;
    assert_eq!(other.unwrap_err(), nothing("wrong_gateway"));
}

#[tokio::test]
async fn a_save_that_gave_no_answer_may_have_happened_and_a_read_never_has() {
    for (failure, code) in [
        (StoreFailure::Locked, "vault_locked"),
        (StoreFailure::Unavailable, "unavailable"),
    ] {
        let here = Here::default();
        let area = here.area();
        let ada = owner(person("ada", "acme"));
        ask::<RemoteGatewaysAdd>(area.as_ref(), &ada, added(GATEWAY))
            .await
            .unwrap();
        *here.store.unsaved.lock().unwrap() = Some(failure);
        let other = under("shed", OTHER);
        let unsaved = ask::<RemoteGatewaysAdd>(area.as_ref(), &ada, other)
            .await
            .unwrap_err();
        assert_eq!(unsaved, unknown(code));
        let kept =
            ask::<RemoteGatewaysRemove>(area.as_ref(), &ada, json!({"remoteGatewayId": "id0"}))
                .await;
        assert_eq!(kept.unwrap_err(), unknown(code));
        *here.store.unread.lock().unwrap() = Some(failure);
        let list = ask::<RemoteGatewaysList>(area.as_ref(), &ada, json!({})).await;
        assert_eq!(list.unwrap_err(), nothing(code));
        let credential = ask::<RemoteGatewaysGetCredential>(
            area.as_ref(),
            &ada,
            json!({"remoteGatewayId": "id0"}),
        )
        .await;
        assert_eq!(credential.unwrap_err(), nothing(code));
    }
}

async fn next_event(connection: &StandInConnection) -> Option<nessa_gateway_frame::Event> {
    for _ in 0..40 {
        if let Some(event) = connection.write() {
            return Some(event);
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    None
}

#[tokio::test]
async fn a_watching_window_is_told_at_once_when_another_caller_removes_or_adds_a_gateway() {
    let here = Here::default();
    let area = here.area();
    let ids = ConnectionIds::default();
    let window = StandInConnection::with_room_for(8, &ids);
    let _window_open = area.opened(window.opened("ada", "acme"));
    let window_caller = owner_on(&window, person("ada", "acme"));
    let cli_caller = owner(person("ada", "acme"));

    ask::<RemoteGatewaysList>(area.as_ref(), &window_caller, json!({}))
        .await
        .unwrap();

    ask::<RemoteGatewaysAdd>(area.as_ref(), &cli_caller, added(GATEWAY))
        .await
        .unwrap();
    let added_event = next_event(&window).await.unwrap();
    assert_eq!(added_event.name, REMOTE_GATEWAYS_LIST_CHANGED);
    assert_eq!(added_event.payload, json!({}));

    ask::<RemoteGatewaysRemove>(
        area.as_ref(),
        &cli_caller,
        json!({"remoteGatewayId": "id0"}),
    )
    .await
    .unwrap();
    let removed_event = next_event(&window).await.unwrap();
    assert_eq!(removed_event.name, REMOTE_GATEWAYS_LIST_CHANGED);
    assert_eq!(removed_event.payload, json!({}));
}

#[tokio::test]
async fn a_connection_that_never_listed_or_already_closed_is_not_told_and_refused_changes_stay_quiet(
) {
    let here = Here::default();
    let area = here.area();
    let ids = ConnectionIds::default();
    let bystander = StandInConnection::with_room_for(8, &ids);
    let _bystander_open = area.opened(bystander.opened("bob", "acme"));
    let window = StandInConnection::with_room_for(8, &ids);
    let window_open = area.opened(window.opened("ada", "acme"));
    let window_caller = owner_on(&window, person("ada", "acme"));
    let cli_caller = owner(person("ada", "acme"));

    ask::<RemoteGatewaysList>(area.as_ref(), &window_caller, json!({}))
        .await
        .unwrap();

    let missing = ask::<RemoteGatewaysRemove>(
        area.as_ref(),
        &cli_caller,
        json!({"remoteGatewayId": "missing"}),
    )
    .await;
    assert_eq!(missing.unwrap_err(), nothing("remote_not_found"));
    assert!(next_event(&window).await.is_none());

    drop(window_open);

    ask::<RemoteGatewaysAdd>(area.as_ref(), &cli_caller, added(GATEWAY))
        .await
        .unwrap();
    assert!(next_event(&bystander).await.is_none());
    assert!(next_event(&window).await.is_none());
}
