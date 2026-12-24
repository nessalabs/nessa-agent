use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use nessa_contract_machines::methods::{
    RemoteGatewaysAdd, RemoteGatewaysGetCredential, RemoteGatewaysList, RemoteGatewaysRemove,
};
use nessa_gateway_frame::testing::{ask, owner, person, Happened, Said};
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
    fn area(&self) -> KeptRemotesArea {
        KeptRemotesArea {
            remotes: Arc::new(RemoteGateways::new(
                self.store.clone(),
                self.ports.clone(),
                self.audit.clone(),
                Arc::new(|| 100),
                Arc::new(|| "id0".to_owned()),
            )),
        }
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
    let answer = ask::<RemoteGatewaysAdd>(&area, &ada, added(GATEWAY)).await;
    assert_eq!(answer.unwrap(), told);
    let listed = ask::<RemoteGatewaysList>(&area, &ada, json!({}))
        .await
        .unwrap();
    assert_eq!(listed, json!({"items": [told]}));
    let credential =
        ask::<RemoteGatewaysGetCredential>(&area, &ada, json!({"remoteGatewayId": "id0"})).await;
    assert_eq!(
        credential.unwrap(),
        json!({"remoteGatewayId": "id0", "credential": "secret"})
    );
    let removed = ask::<RemoteGatewaysRemove>(&area, &ada, json!({"remoteGatewayId": "id0"})).await;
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
        let refused = ask::<RemoteGatewaysAdd>(&area, &ada, params)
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
    let unrecorded = ask::<RemoteGatewaysAdd>(&area, &ada, added(GATEWAY)).await;
    assert_eq!(unrecorded.unwrap_err(), nothing("audit_unavailable"));
    here.audit.down.store(false, Ordering::SeqCst);
    here.ports.taken.store(true, Ordering::SeqCst);
    let no_port = ask::<RemoteGatewaysAdd>(&area, &ada, added(GATEWAY)).await;
    assert_eq!(no_port.unwrap_err(), nothing("remote_no_port"));
    here.ports.taken.store(false, Ordering::SeqCst);
    let missing = ask::<RemoteGatewaysRemove>(&area, &ada, json!({"remoteGatewayId": "id9"})).await;
    assert_eq!(missing.unwrap_err(), nothing("remote_not_found"));
    let unread =
        ask::<RemoteGatewaysGetCredential>(&area, &ada, json!({"remoteGatewayId": "id9"})).await;
    assert_eq!(unread.unwrap_err(), nothing("remote_not_found"));
    ask::<RemoteGatewaysAdd>(&area, &ada, added(GATEWAY))
        .await
        .unwrap();
    let twice = ask::<RemoteGatewaysAdd>(&area, &ada, under("shed", GATEWAY)).await;
    assert_eq!(twice.unwrap_err(), nothing("remote_exists"));
    let other = ask::<RemoteGatewaysAdd>(&area, &ada, added(OTHER)).await;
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
        ask::<RemoteGatewaysAdd>(&area, &ada, added(GATEWAY))
            .await
            .unwrap();
        *here.store.unsaved.lock().unwrap() = Some(failure);
        let other = under("shed", OTHER);
        let unsaved = ask::<RemoteGatewaysAdd>(&area, &ada, other)
            .await
            .unwrap_err();
        assert_eq!(unsaved, unknown(code));
        let kept =
            ask::<RemoteGatewaysRemove>(&area, &ada, json!({"remoteGatewayId": "id0"})).await;
        assert_eq!(kept.unwrap_err(), unknown(code));
        *here.store.unread.lock().unwrap() = Some(failure);
        let list = ask::<RemoteGatewaysList>(&area, &ada, json!({})).await;
        assert_eq!(list.unwrap_err(), nothing(code));
        let credential =
            ask::<RemoteGatewaysGetCredential>(&area, &ada, json!({"remoteGatewayId": "id0"}))
                .await;
        assert_eq!(credential.unwrap_err(), nothing(code));
    }
}
