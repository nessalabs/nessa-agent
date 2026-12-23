//! The session port's shared contract on the store a deployment uses: records
//! in Postgres, written under a leader's term.

use nessa_agent_engine::agent_execution::sessions::{
    contract_tests::{
        saved_session_contract, session_storage_contract, HarnessFuture, StorageFaults,
        StorageHarness,
    },
    SessionStorage,
};
use nessa_deployment::DeploymentId;
use nessa_postgres::{record_store, DeploymentSchemas, Pool, PoolOptions};
use nessa_session_store::RecordStorage;
use std::{any::Any, path::PathBuf, sync::Arc};

struct Postgres {
    pool: Pool,
    schemas: DeploymentSchemas,
    root: PathBuf,
}

impl Postgres {
    fn records(&self) -> String {
        format!("{}.es_records", self.schemas.records)
    }

    async fn run(&self, sql: &str) {
        let client = self.pool.get().await.unwrap();
        client.batch_execute(sql).await.unwrap();
    }
}

impl StorageHarness for Postgres {
    fn open(&self) -> HarnessFuture<'_, Arc<dyn SessionStorage>> {
        Box::pin(async {
            let store = record_store(&self.pool, &self.schemas);
            let storage = RecordStorage::shared(&self.root, store).unwrap().fenced(1);
            storage.initialize().await.unwrap();
            Arc::new(storage) as Arc<dyn SessionStorage>
        })
    }
}

impl StorageFaults for Postgres {
    fn refuse_after(&self, count: u64) -> HarnessFuture<'_, ()> {
        Box::pin(async move {
            let (records, schema) = (self.records(), &self.schemas.records);
            self.run(&format!(
                "DO $setup$ DECLARE kept bigint; BEGIN \
                   SELECT count(*) INTO kept FROM {records}; \
                   EXECUTE format('CREATE FUNCTION {schema}.contract_refusal() RETURNS trigger \
                     LANGUAGE plpgsql AS $body$ BEGIN \
                       IF (SELECT count(*) FROM {records}) >= %s THEN \
                         RAISE EXCEPTION ''contract refusal''; END IF; \
                       RETURN NEW; END $body$', kept + {count}); \
                 END $setup$; \
                 CREATE TRIGGER contract_refusal BEFORE INSERT ON {records} \
                   FOR EACH ROW EXECUTE FUNCTION {schema}.contract_refusal();"
            ))
            .await;
        })
    }

    fn accept(&self) -> HarnessFuture<'_, ()> {
        Box::pin(async {
            let schema = &self.schemas.records;
            self.run(&format!(
                "DROP FUNCTION {schema}.contract_refusal() CASCADE;"
            ))
            .await;
        })
    }

    fn hold(&self) -> HarnessFuture<'_, Box<dyn Any + Send>> {
        Box::pin(async {
            let client = self.pool.get().await.unwrap();
            let lock = format!("BEGIN; LOCK TABLE {} IN EXCLUSIVE MODE;", self.records());
            client.batch_execute(&lock).await.unwrap();
            let (held, released) = tokio::sync::oneshot::channel::<()>();
            tokio::spawn(async move {
                let _ = released.await;
                client.batch_execute("ROLLBACK").await.unwrap();
            });
            Box::new(held) as Box<dyn Any + Send>
        })
    }

    fn damage_last(&self) -> HarnessFuture<'_, ()> {
        Box::pin(async {
            let records = self.records();
            let client = self.pool.get().await.unwrap();
            let changed = client
                .execute(
                    &format!(
                        "UPDATE {records} SET payload='\\x00' WHERE (lifetime,\"offset\")= \
                         (SELECT lifetime,\"offset\" FROM {records} \
                          ORDER BY lifetime DESC,\"offset\" DESC LIMIT 1)"
                    ),
                    &[],
                )
                .await
                .unwrap();
            assert_eq!(changed, 1);
        })
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_postgres_store_keeps_the_session_storage_contract() {
    let Ok(url) = std::env::var("NESSA_POSTGRES_URL") else {
        eprintln!("NESSA_POSTGRES_URL is not set; the Postgres contract did not run");
        return;
    };
    let nanos = std::time::SystemTime::UNIX_EPOCH
        .elapsed()
        .unwrap()
        .subsec_nanos();
    let deployment = DeploymentId::new(format!("contract-{}-{nanos}", std::process::id())).unwrap();
    let directory = tempfile::tempdir().unwrap();
    let store = Arc::new(Postgres {
        pool: Pool::new(&url, PoolOptions::default()).unwrap(),
        schemas: DeploymentSchemas::for_deployment(&deployment),
        root: directory.path().join("sessions"),
    });
    let checked = store.clone();
    let outcome = tokio::spawn(async move {
        session_storage_contract(&*checked).await;
        saved_session_contract(&*checked, &*checked).await;
    })
    .await;
    let schema = &store.schemas.records;
    store.run(&format!("DROP SCHEMA {schema} CASCADE")).await;
    outcome.unwrap();
}
