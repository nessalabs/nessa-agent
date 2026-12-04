use crate::{
    ensure_schema, schema::valid_identifier, Pool, PoolOptions, PostgresError, SchemaComponent,
};
use nessa_deployment::application::{
    Applied, ChangeNotify, RegistryError, RegistryScope, RegistryStore, Revision, StoredDocument,
};
use nessa_deployment::Epoch;
use std::{
    collections::HashMap,
    future::Future,
    sync::{mpsc, Arc, Mutex},
    time::Duration,
};

const REGISTRY: SchemaComponent = SchemaComponent {
    name: "registry_documents",
    version: 1,
    create: "CREATE TABLE {schema}.registry_fence(
               singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
               epoch bigint NOT NULL CHECK (epoch >= 0));
             INSERT INTO {schema}.registry_fence(singleton,epoch) VALUES(true,0);
             CREATE TABLE {schema}.registry_documents(
               scope text PRIMARY KEY,
               revision bigint NOT NULL CHECK (revision > 0),
               body bytea NOT NULL);",
};

pub struct PostgresRegistry {
    shared: Arc<Shared>,
    runtime: Option<tokio::runtime::Runtime>,
}

struct Shared {
    pool: Pool,
    sql: Statements,
    subscribers: Mutex<HashMap<RegistryScope, Vec<mpsc::Sender<Revision>>>>,
}

struct Statements {
    raise: String,
    load: String,
    fence: String,
    insert: String,
    update: String,
    revisions: String,
}

impl PostgresRegistry {
    pub fn open(
        url: &str,
        options: PoolOptions,
        schema: &str,
        poll: Duration,
    ) -> Result<Self, PostgresError> {
        if !valid_identifier(schema) {
            return Err(PostgresError::Invalid(format!("schema name {schema:?}")));
        }
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("nessa-registry")
            .enable_all()
            .build()
            .map_err(|error| PostgresError::Unavailable(error.to_string()))?;
        let pool = Pool::new(url, options)?;
        let fence = format!("\"{schema}\".registry_fence");
        let documents = format!("\"{schema}\".registry_documents");
        let shared = Arc::new(Shared {
            pool,
            sql: Statements {
                raise: format!("UPDATE {fence} SET epoch=greatest(epoch,$1) RETURNING epoch"),
                load: format!("SELECT revision, body FROM {documents} WHERE scope=$1"),
                fence: format!("SELECT epoch FROM {fence} FOR SHARE"),
                insert: format!(
                    "INSERT INTO {documents}(scope,revision,body) VALUES($1,1,$2)
                     ON CONFLICT(scope) DO NOTHING RETURNING revision"
                ),
                update: format!(
                    "UPDATE {documents} SET revision=revision+1, body=$3
                     WHERE scope=$1 AND revision=$2 RETURNING revision"
                ),
                revisions: format!("SELECT scope, revision FROM {documents}"),
            },
            subscribers: Mutex::default(),
        });
        let store = Self {
            shared,
            runtime: Some(runtime),
        };
        let schema = schema.to_owned();
        let pool = store.shared.pool.clone();
        store.run(async move { ensure_schema(&pool, &schema, REGISTRY).await })?;
        store.spawn_watch(poll);
        Ok(store)
    }

    fn runtime(&self) -> &tokio::runtime::Runtime {
        self.runtime.as_ref().expect("present until drop")
    }

    fn run<T: Send + 'static>(&self, work: impl Future<Output = T> + Send + 'static) -> T {
        let (answer, answered) = mpsc::sync_channel(1);
        self.runtime().spawn(async move {
            let _ = answer.send(work.await);
        });
        answered
            .recv()
            .expect("the registry runtime answers every query it was given")
    }

    fn spawn_watch(&self, poll: Duration) {
        let shared = Arc::downgrade(&self.shared);
        self.runtime().spawn(async move {
            let mut seen: HashMap<String, i64> = HashMap::new();
            loop {
                nessa_timer::clock::sleep(poll).await;
                let Some(shared) = shared.upgrade() else {
                    return;
                };
                let Ok(client) = shared.pool.get().await else {
                    continue;
                };
                let Ok(rows) = client.query(&shared.sql.revisions, &[]).await else {
                    continue;
                };
                drop(client);
                for row in rows {
                    let scope: String = row.get(0);
                    let revision: i64 = row.get(1);
                    if seen.insert(scope.clone(), revision) == Some(revision) {
                        continue;
                    }
                    shared.notify(&RegistryScope::new(scope), Revision::new(revision as u64));
                }
            }
        });
    }
}

impl Drop for PostgresRegistry {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}

impl Shared {
    fn notify(&self, scope: &RegistryScope, revision: Revision) {
        let mut subscribers = self
            .subscribers
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(waiting) = subscribers.get_mut(scope) {
            waiting.retain(|subscriber| subscriber.send(revision).is_ok());
        }
    }
}

fn unavailable(error: impl std::fmt::Display) -> RegistryError {
    RegistryError::Unavailable(error.to_string())
}

fn epoch_value(epoch: Epoch) -> Result<i64, RegistryError> {
    i64::try_from(epoch.get()).map_err(unavailable)
}

impl RegistryStore for PostgresRegistry {
    fn raise(&self, epoch: Epoch) -> Result<(), RegistryError> {
        let shared = Arc::clone(&self.shared);
        let mine = epoch_value(epoch)?;
        self.run(async move {
            let client = shared.pool.get().await.map_err(unavailable)?;
            let fence: i64 = client
                .query_one(&shared.sql.raise, &[&mine])
                .await
                .map_err(unavailable)?
                .get(0);
            if fence > mine {
                return Err(RegistryError::Deposed);
            }
            Ok(())
        })
    }

    fn load(&self, scope: &RegistryScope) -> Result<Option<StoredDocument>, RegistryError> {
        let shared = Arc::clone(&self.shared);
        let scope = scope.as_str().to_owned();
        self.run(async move {
            let client = shared.pool.get().await.map_err(unavailable)?;
            let row = client
                .query_opt(&shared.sql.load, &[&scope])
                .await
                .map_err(unavailable)?;
            Ok(row.map(|row| StoredDocument {
                revision: Revision::new(row.get::<_, i64>(0) as u64),
                body: row.get(1),
            }))
        })
    }

    fn apply(
        &self,
        epoch: Epoch,
        scope: &RegistryScope,
        expected: Option<Revision>,
        body: &[u8],
    ) -> Result<Applied, RegistryError> {
        let shared = Arc::clone(&self.shared);
        let mine = epoch_value(epoch)?;
        let name = scope.as_str().to_owned();
        let body = body.to_vec();
        let expected = expected
            .map(|revision| i64::try_from(revision.get()).map_err(unavailable))
            .transpose()?;
        let applied = self.run(async move {
            let mut client = shared.pool.get().await.map_err(unavailable)?;
            let transaction = client.transaction().await.map_err(unavailable)?;
            let fence: i64 = transaction
                .query_one(&shared.sql.fence, &[])
                .await
                .map_err(unavailable)?
                .get(0);
            if fence != mine {
                return Ok(Applied::Deposed);
            }
            let row = match expected {
                None => transaction
                    .query_opt(&shared.sql.insert, &[&name, &body])
                    .await
                    .map_err(unavailable)?,
                Some(expected) => transaction
                    .query_opt(&shared.sql.update, &[&name, &expected, &body])
                    .await
                    .map_err(unavailable)?,
            };
            let Some(row) = row else {
                return Ok(Applied::Conflict);
            };
            transaction.commit().await.map_err(unavailable)?;
            Ok(Applied::Committed(Revision::new(
                row.get::<_, i64>(0) as u64
            )))
        })?;
        if let Applied::Committed(revision) = applied {
            self.shared.notify(scope, revision);
        }
        Ok(applied)
    }
}

impl ChangeNotify for PostgresRegistry {
    fn subscribe(&self, scope: &RegistryScope) -> mpsc::Receiver<Revision> {
        let (sender, receiver) = mpsc::channel();
        self.shared
            .subscribers
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .entry(scope.clone())
            .or_default()
            .push(sender);
        receiver
    }
}
