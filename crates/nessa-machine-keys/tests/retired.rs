#![cfg(unix)]

use std::{
    collections::BTreeSet,
    path::PathBuf,
    sync::{
        atomic::{AtomicU32, Ordering},
        Arc,
    },
    time::Duration,
};

use nessa_data::{Epoch, PostgresTarget, SqlStore};
use nessa_machine_keys::{SqlRetiredKeys, SCHEMA};
use nessa_postgres::{BlockingDatabase, PoolOptions};
use workspace_sdk::{
    domain::machines::{Applied, Labels, MachineError, MachineKey, MachineRef, Removal},
    ports::{IMachines, IRetiredKeys},
    providers::CloudMachines,
    testing::{IContractCloud, MemoryRetiredKeys, StandInCloud, Step, Trouble},
};

fn key(name: &str) -> MachineKey {
    MachineKey::new(format!("machine-{name}")).unwrap()
}

fn keys(names: &[&str]) -> Vec<MachineKey> {
    names.iter().map(|name| key(name)).collect()
}

fn set(names: &[&str]) -> BTreeSet<MachineKey> {
    keys(names).into_iter().collect()
}

fn machines(cloud: &StandInCloud, keys: SqlRetiredKeys) -> CloudMachines {
    CloudMachines::builder(cloud.cloud(), Arc::new(keys))
        .build()
        .unwrap()
}

trait Place {
    fn opened(&self, epoch: u64) -> SqlRetiredKeys;
}

struct File {
    _directory: tempfile::TempDir,
    path: PathBuf,
}

impl Place for File {
    fn opened(&self, epoch: u64) -> SqlRetiredKeys {
        let store = SqlStore::sqlite(&self.path, SCHEMA, Epoch::new(epoch).unwrap()).unwrap();
        SqlRetiredKeys::new(store)
    }
}

fn file() -> Box<dyn Place> {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("machines");
    nessa_local_storage::create_directory(&private).unwrap();
    Box::new(File {
        path: private.join("keys.sqlite3"),
        _directory: directory,
    })
}

struct Shared(PostgresTarget);

impl Place for Shared {
    fn opened(&self, epoch: u64) -> SqlRetiredKeys {
        let store = SqlStore::postgres(&self.0, SCHEMA, Epoch::new(epoch).unwrap()).unwrap();
        SqlRetiredKeys::new(store)
    }
}

fn shared() -> Option<Box<dyn Place>> {
    static MADE: AtomicU32 = AtomicU32::new(0);
    let Ok(url) = std::env::var("NESSA_POSTGRES_URL") else {
        eprintln!("NESSA_POSTGRES_URL is not set; the given-up keys were not tried on Postgres");
        return None;
    };
    Some(Box::new(Shared(PostgresTarget {
        database: BlockingDatabase::open(&url, PoolOptions::default()).unwrap(),
        schema: format!(
            "machine_keys_{}_{}",
            std::process::id(),
            MADE.fetch_add(1, Ordering::Relaxed)
        ),
    })))
}

fn places() -> Vec<Box<dyn Place>> {
    [Some(file()), shared()].into_iter().flatten().collect()
}

async fn keeps_the_contract(store: &dyn IRetiredKeys) {
    assert_eq!(store.retired(&[]).await, Ok(BTreeSet::new()));
    assert_eq!(store.retired(&keys(&["one"])).await, Ok(BTreeSet::new()));
    store.retire(&key("one")).await.unwrap();
    store.retire(&key("one")).await.unwrap();
    store.retire(&key("Two")).await.unwrap();
    assert_eq!(
        store
            .retired(&keys(&["one", "two", "Two", "one", "three"]))
            .await,
        Ok(set(&["one", "Two"]))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_machinekeys_001_every_store_answers_the_same() {
    keeps_the_contract(&MemoryRetiredKeys::default()).await;
    for place in places() {
        keeps_the_contract(&place.opened(1)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_machinekeys_001_a_long_list_is_answered_whole() {
    for place in places() {
        let store = place.opened(1);
        let asked: Vec<MachineKey> = (0..1_203).map(|n| key(&n.to_string())).collect();
        let given_up: BTreeSet<MachineKey> = [0, 499, 500, 501, 999, 1_000, 1_202]
            .map(|n: usize| asked[n].clone())
            .into();
        for key in &given_up {
            store.retire(key).await.unwrap();
        }
        assert_eq!(store.retired(&asked).await, Ok(given_up));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_machinekeys_002_a_key_stays_given_up_after_a_restart() {
    for place in places() {
        place.opened(1).retire(&key("one")).await.unwrap();
        for epoch in [1, 2] {
            assert_eq!(
                place.opened(epoch).retired(&keys(&["one", "two"])).await,
                Ok(set(&["one"]))
            );
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_machinekeys_002_everyone_on_the_store_sees_it_at_once() {
    for place in places() {
        let (one, other) = (place.opened(1), place.opened(1));
        one.retire(&key("one")).await.unwrap();
        assert_eq!(other.retired(&keys(&["one"])).await, Ok(set(&["one"])));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_machinekeys_003_a_deposed_gateway_gives_nothing_up() {
    for place in places() {
        let old = place.opened(1);
        old.retire(&key("one")).await.unwrap();
        let new = place.opened(2);
        assert_eq!(old.retire(&key("two")).await, Err(MachineError::Records));
        assert_eq!(
            old.retired(&keys(&["one", "two"])).await,
            Err(MachineError::Records)
        );
        assert_eq!(new.retired(&keys(&["one", "two"])).await, Ok(set(&["one"])));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_machinekeys_003_a_deposed_gateway_gets_no_machine() {
    for place in places() {
        let cloud = StandInCloud::new();
        let old = machines(&cloud, place.opened(1));
        place.opened(2);
        let asked = old.create(&cloud.request(), &key("one")).await;
        assert_eq!(asked.err(), Some(MachineError::Records));
        cloud.act_late().await;
        assert!(cloud.billed().is_empty());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_machinekeys_003_a_gateway_deposed_while_it_asks_is_not_told_nothing_happened() {
    for place in places() {
        let cloud = StandInCloud::new();
        let old = machines(&cloud, place.opened(1));
        let slow = Duration::from_secs(2);
        cloud.trouble(Step::Create, Trouble::Slow(slow));
        let request = cloud.request();
        let one = key("one");
        let (asked, ()) = tokio::join!(old.create(&request, &one), async {
            while cloud.asked() < 2 {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            place.opened(2);
            assert!(cloud.billed().is_empty());
        });
        let error = asked.err().unwrap();
        assert_eq!(error, MachineError::Records);
        assert_eq!(error.applied(), Applied::Unknown);
        assert_eq!(cloud.billed().len(), 1);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_machinekeys_003_a_store_that_cannot_answer_never_answers_less() {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("machines");
    nessa_local_storage::create_directory(&private).unwrap();
    let sql = SqlStore::sqlite(&private.join("keys.sqlite3"), SCHEMA, Epoch::FIRST).unwrap();
    let store = SqlRetiredKeys::new(sql.clone());
    store.retire(&key("one")).await.unwrap();
    sql.write(|tx| tx.execute_batch("DROP TABLE retired_machine_keys"))
        .unwrap();
    assert_eq!(
        store.retired(&keys(&["one"])).await,
        Err(MachineError::Records)
    );
    assert_eq!(store.retire(&key("two")).await, Err(MachineError::Records));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_machinekeys_004_a_machine_that_arrives_after_its_key_was_given_up_is_found_out() {
    for place in places() {
        let cloud = StandInCloud::new();
        let before = machines(&cloud, place.opened(1));
        let late = MachineRef::new(key("late"));
        cloud.trouble(Step::Create, Trouble::Late);
        let asked = before.create(&cloud.request(), late.key()).await;
        assert_eq!(asked.err(), Some(MachineError::ProvisioningUncertain));
        before.remove(&late).await.unwrap();
        cloud.act_late().await;
        assert_eq!(cloud.billed().len(), 1);

        let after = machines(&cloud, place.opened(2));
        let listed = after.list(&Labels::default()).await.unwrap();
        let found: Vec<_> = listed
            .machines
            .iter()
            .map(|view| (view.machine.key().clone(), view.retired))
            .collect();
        assert_eq!(found, [(late.key().clone(), true)]);
        assert_eq!(
            after.create(&cloud.request(), late.key()).await.err(),
            Some(MachineError::KeyRetired)
        );
        assert_eq!(after.remove(&late).await, Ok(Removal::Removed));
        assert!(cloud.billed().is_empty());
    }
}
