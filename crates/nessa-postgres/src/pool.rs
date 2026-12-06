use crate::PostgresError;
use async_trait::async_trait;
use std::{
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
}

struct Inner {
    config: Config,
    idle: Mutex<Vec<Client>>,
    permits: Arc<Semaphore>,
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
            }),
        })
    }

    pub(crate) fn single(url: &str) -> Result<Self, PostgresError> {
        Self::new(
            url,
            PoolOptions {
                size: 1,
                ..PoolOptions::default()
            },
        )
    }

    pub async fn get(&self) -> Result<PooledClient, PostgresError> {
        let permit = Arc::clone(&self.inner.permits)
            .acquire_owned()
            .await
            .map_err(|_| PostgresError::Unavailable("pool closed".into()))?;
        let reused = {
            let mut idle = self.inner.idle.lock().unwrap_or_else(|p| p.into_inner());
            idle.retain(|client| !client.is_closed());
            idle.pop()
        };
        let client = match reused {
            Some(client) => client,
            None => {
                let (client, connection) = self.inner.config.connect(NoTls).await?;
                tokio::spawn(async move {
                    let _ = connection.await;
                });
                client
            }
        };
        Ok(PooledClient {
            client: Some(client),
            pool: Arc::clone(&self.inner),
            _permit: permit,
        })
    }
}

pub struct PooledClient {
    client: Option<Client>,
    pool: Arc<Inner>,
    _permit: OwnedSemaphorePermit,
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
                    .push(client);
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
