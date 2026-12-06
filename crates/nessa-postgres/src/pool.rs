use crate::PostgresError;
use async_trait::async_trait;
use std::{
    collections::HashMap,
    ops::{Deref, DerefMut},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio_postgres::{Client, Config, NoTls};

#[derive(Clone, Debug)]
pub struct PoolOptions {
    pub size: usize,
    pub connect_timeout: Duration,
}

impl Default for PoolOptions {
    fn default() -> Self {
        Self {
            size: 16,
            connect_timeout: Duration::from_secs(5),
        }
    }
}

const LEASE_CONNECTIONS: usize = 2;

pub struct LeaseConnections(Pool);

impl LeaseConnections {
    pub fn open(url: &str) -> Result<Self, PostgresError> {
        Pool::new(
            url,
            PoolOptions {
                size: LEASE_CONNECTIONS,
                ..PoolOptions::default()
            },
        )
        .map(Self)
    }

    pub(crate) fn into_pool(self) -> Pool {
        self.0
    }
}

#[derive(Clone)]
pub struct Pool {
    inner: Arc<Inner>,
    tenant: Option<Tenant>,
}

#[derive(Clone)]
struct Tenant {
    role: Arc<str>,
    quota: Arc<Semaphore>,
}

struct Inner {
    config: Config,
    idle: Mutex<Vec<Idle>>,
    permits: Arc<Semaphore>,
    quotas: Mutex<HashMap<Arc<str>, Quota>>,
}

struct Quota {
    size: usize,
    permits: Arc<Semaphore>,
}

struct Idle {
    client: Client,
    role: Option<Arc<str>>,
}

impl Pool {
    pub fn new(url: &str, options: PoolOptions) -> Result<Self, PostgresError> {
        if options.size == 0 {
            return Err(PostgresError::Invalid(
                "pool size must be at least 1".into(),
            ));
        }
        let mut config: Config = url
            .parse()
            .map_err(|error: tokio_postgres::Error| PostgresError::Invalid(error.to_string()))?;
        config.connect_timeout(options.connect_timeout);
        Ok(Self {
            inner: Arc::new(Inner {
                config,
                idle: Mutex::new(Vec::new()),
                permits: Arc::new(Semaphore::new(options.size)),
                quotas: Mutex::default(),
            }),
            tenant: None,
        })
    }

    pub(crate) fn as_role(&self, role: &str, quota: usize) -> Result<Self, PostgresError> {
        let mut quotas = self.inner.quotas.lock().unwrap_or_else(|p| p.into_inner());
        let (role, held) = match quotas.get_key_value(role) {
            Some((role, held)) => (Arc::clone(role), held),
            None => {
                let role: Arc<str> = role.into();
                let held = quotas.entry(Arc::clone(&role)).or_insert(Quota {
                    size: quota,
                    permits: Arc::new(Semaphore::new(quota)),
                });
                (role, &*held)
            }
        };
        if held.size != quota {
            return Err(PostgresError::Invalid(format!(
                "{role} already has a connection quota of {}, not {quota}",
                held.size
            )));
        }
        Ok(Self {
            inner: Arc::clone(&self.inner),
            tenant: Some(Tenant {
                quota: Arc::clone(&held.permits),
                role,
            }),
        })
    }

    pub(crate) fn role(&self) -> Option<&str> {
        self.tenant.as_ref().map(|tenant| &*tenant.role)
    }

    pub async fn get(&self) -> Result<PooledClient, PostgresError> {
        let closed = |_| PostgresError::Unavailable("pool closed".into());
        let quota = match &self.tenant {
            Some(tenant) => Some(
                Arc::clone(&tenant.quota)
                    .acquire_owned()
                    .await
                    .map_err(closed)?,
            ),
            None => None,
        };
        let permit = Arc::clone(&self.inner.permits)
            .acquire_owned()
            .await
            .map_err(closed)?;
        let wanted = self.tenant.as_ref().map(|tenant| Arc::clone(&tenant.role));
        let reused = {
            let mut idle = self.inner.idle.lock().unwrap_or_else(|p| p.into_inner());
            idle.retain(|idle| !idle.client.is_closed());
            let same = idle.iter().rposition(|idle| idle.role == wanted);
            match same {
                Some(index) => Some(idle.swap_remove(index)),
                None => idle.pop(),
            }
        };
        let idle = match reused {
            Some(idle) => idle,
            None => {
                let (client, connection) = self.inner.config.connect(NoTls).await?;
                tokio::spawn(async move {
                    let _ = connection.await;
                });
                Idle { client, role: None }
            }
        };
        if idle.role != wanted {
            idle.client
                .batch_execute(&set_role(wanted.as_deref()))
                .await?;
        }
        Ok(PooledClient {
            client: Some(idle.client),
            role: wanted,
            pool: Arc::clone(&self.inner),
            _permit: permit,
            _quota: quota,
        })
    }
}

fn set_role(role: Option<&str>) -> String {
    match role {
        Some(role) => format!("SET ROLE \"{role}\""),
        None => "RESET ROLE".into(),
    }
}

pub struct PooledClient {
    client: Option<Client>,
    role: Option<Arc<str>>,
    pool: Arc<Inner>,
    _permit: OwnedSemaphorePermit,
    _quota: Option<OwnedSemaphorePermit>,
}

impl Deref for PooledClient {
    type Target = Client;
    fn deref(&self) -> &Client {
        self.client.as_ref().expect("present until drop")
    }
}

impl DerefMut for PooledClient {
    fn deref_mut(&mut self) -> &mut Client {
        self.client.as_mut().expect("present until drop")
    }
}

impl Drop for PooledClient {
    fn drop(&mut self) {
        if let Some(client) = self.client.take() {
            if !client.is_closed() {
                self.pool
                    .idle
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .push(Idle {
                        client,
                        role: self.role.take(),
                    });
            }
        }
    }
}

#[async_trait]
impl event_stream::infrastructure::PostgresConnections for Pool {
    async fn connection(
        &self,
    ) -> event_stream::Result<event_stream::infrastructure::PostgresConnection> {
        let client = self
            .get()
            .await
            .map_err(|error| event_stream::Error::StoreWriteFailed(error.to_string()))?;
        Ok(Box::new(client))
    }
}
