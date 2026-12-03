use super::*;
use crate::remote_gateways::application::service::AuditUnavailable;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Default)]
struct Store {
    list: Mutex<RemoteList>,
    locked: bool,
    saves: AtomicU64,
}

impl RemoteStore for Store {
    fn load(&self) -> Result<RemoteList, StoreFailure> {
        if self.locked {
            return Err(StoreFailure::Locked);
        }
        Ok(self.list.lock().unwrap().clone())
    }
    fn save(&self, list: &RemoteList) -> Result<(), StoreFailure> {
        self.saves.fetch_add(1, Ordering::SeqCst);
        *self.list.lock().unwrap() = list.clone();
        Ok(())
    }
}

struct Ports(Option<u16>);

impl RemotePorts for Ports {
    fn free(&self, _: &[u16]) -> Option<u16> {
        self.0
    }
}

#[derive(Default)]
struct Audit {
    records: Mutex<Vec<RemoteRecord>>,
    down: bool,
}

impl RemoteAudit for Audit {
    fn record(&self, record: &RemoteRecord) -> Result<(), AuditUnavailable> {
        if self.down {
            return Err(AuditUnavailable);
        }
        self.records.lock().unwrap().push(record.clone());
        Ok(())
    }
}

fn caller() -> RemoteCaller {
    RemoteCaller {
        organization_id: "org".into(),
        principal_id: "owner".into(),
        credential_id: "cli".into(),
    }
}

fn remote(gateway: &str) -> NewRemote {
    NewRemote {
        ssh_alias: "box".into(),
        gateway_id: gateway.into(),
        build_version: "0.2.2".into(),
        credential: "secret".into(),
    }
}

fn service(store: Arc<Store>, audit: Arc<Audit>, port: Option<u16>) -> RemoteGateways {
    let next = Arc::new(AtomicU64::new(0));
    RemoteGateways::new(
        store,
        Arc::new(Ports(port)),
        audit,
        Arc::new(|| 100),
        Arc::new(move || format!("id{}", next.fetch_add(1, Ordering::SeqCst))),
    )
}

#[test]
fn add_keeps_the_entry_and_its_evidence_and_the_credential_reads_back() {
    let store = Arc::new(Store::default());
    let audit = Arc::new(Audit::default());
    let remotes = service(store.clone(), audit.clone(), Some(5000));
    let added = remotes.add(remote("g1"), caller()).unwrap();
    assert_eq!((added.local_port, added.added_at), (5000, 100));
    assert_eq!(remotes.list().unwrap().len(), 1);
    assert_eq!(remotes.credential(&added.id).unwrap(), "secret");
    let records = audit.records.lock().unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].caller, caller());
    assert!(matches!(records[0].change, RemoteChange::Added(_)));
}

#[test]
fn a_change_whose_evidence_cannot_be_kept_is_undone() {
    let store = Arc::new(Store::default());
    let audit = Arc::new(Audit {
        down: true,
        ..Audit::default()
    });
    let remotes = service(store.clone(), audit, Some(5000));
    assert_eq!(
        remotes.add(remote("g1"), caller()).err(),
        Some(RemoteFailure::AuditUnavailable)
    );
    assert!(remotes.list().unwrap().is_empty());
    assert_eq!(store.saves.load(Ordering::SeqCst), 2);
}

#[test]
fn refusals_change_nothing() {
    let store = Arc::new(Store::default());
    let audit = Arc::new(Audit::default());
    let remotes = service(store.clone(), audit.clone(), Some(5000));
    let added = remotes.add(remote("g1"), caller()).unwrap();
    assert_eq!(
        remotes.add(remote("g2"), caller()).err(),
        Some(RemoteFailure::Refused(RemoteRefusal::WrongGateway))
    );
    assert_eq!(
        remotes.remove("nope", caller()).err(),
        Some(RemoteFailure::Refused(RemoteRefusal::NotFound))
    );
    assert_eq!(audit.records.lock().unwrap().len(), 1);
    assert!(remotes.remove(&added.id, caller()).is_ok());
    assert!(matches!(
        audit.records.lock().unwrap()[1].change,
        RemoteChange::Removed(_)
    ));
    let full = service(Arc::new(Store::default()), Arc::new(Audit::default()), None);
    assert_eq!(
        full.add(remote("g1"), caller()).err(),
        Some(RemoteFailure::NoFreePort)
    );
    let locked = service(
        Arc::new(Store {
            locked: true,
            ..Store::default()
        }),
        Arc::new(Audit::default()),
        Some(1),
    );
    assert_eq!(locked.list().err(), Some(RemoteFailure::VaultLocked));
}
