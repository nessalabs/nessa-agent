use crate::{DeploymentRole, PostgresError};
use async_trait::async_trait;
use std::{
    collections::HashMap,
    error::Error as StdError,
    io,
    ops::{Deref, DerefMut},
    sync::{Arc, Mutex, Weak},
    time::Duration,
};
use tls::MakeRustlsConnect;
pub use tls::TlsMode;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio_postgres::{config::SslMode, Client, Config, NoTls};

#[path = "pool_tls.rs"]
mod tls;

#[derive(Clone, Debug)]
pub struct PoolOptions {
    pub size: usize,
    pub connect_timeout: Duration,
    pub acquire_timeout: Duration,
    pub tls: TlsMode,
    pub root_ca_pem: Option<Vec<u8>>,
}

impl Default for PoolOptions {
    fn default() -> Self {
        Self {
            size: 16,
            connect_timeout: Duration::from_secs(5),
            acquire_timeout: Duration::from_secs(10),
            tls: TlsMode::Prefer,
            root_ca_pem: None,
        }
    }
}

impl PoolOptions {
    pub fn from_env() -> Result<Self, PostgresError> {
        let tls_mode = std::env::var("NESSA_POSTGRES_TLS_MODE").ok();
        let root_ca_pem = std::env::var("NESSA_POSTGRES_ROOT_CA_PEM").ok();
        Self::from_env_values(tls_mode.as_deref(), root_ca_pem.as_deref())
    }

    pub(crate) fn from_env_values(
        tls_mode: Option<&str>,
        root_ca_pem: Option<&str>,
    ) -> Result<Self, PostgresError> {
        let mut options = Self::default();
        if let Some(raw) = tls_mode.map(str::trim).filter(|value| !value.is_empty()) {
            options.tls = match raw.to_ascii_lowercase().as_str() {
                "require" => TlsMode::Require,
                "prefer" => TlsMode::Prefer,
                "disable" => TlsMode::Disable,
                other => {
                    return Err(PostgresError::Invalid(format!(
                        "invalid NESSA_POSTGRES_TLS_MODE '{other}'; expected require, prefer, or disable"
                    )));
                }
            };
        }
        if let Some(raw) = root_ca_pem.map(str::trim).filter(|value| !value.is_empty()) {
            options.root_ca_pem = Some(raw.as_bytes().to_vec());
        }
        Ok(options)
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

    pub fn open_as(url: &str, role: &DeploymentRole) -> Result<Self, PostgresError> {
        let Self(pool) = Self::open(url)?;
        Ok(Self(pool.as_role(role, None)?))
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
    role: DeploymentRole,
    name: Arc<str>,
    quota: Option<Arc<Quota>>,
}

struct Inner {
    config: Config,
    tls: Option<MakeRustlsConnect>,
    connect_timeout: Duration,
    acquire_timeout: Duration,
    idle: Mutex<Vec<Idle>>,
    permits: Arc<Semaphore>,
    size: usize,
    quotas: Mutex<HashMap<String, Weak<Quota>>>,
}

struct Quota {
    size: usize,
    permits: Arc<Semaphore>,
}

struct Idle {
    client: Client,
    role: Option<Arc<str>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UrlSslMode {
    Disable,
    Prefer,
    Require,
    VerifyCa,
    VerifyFull,
}

fn parse_keyword_ssl_mode(
    url: &str,
    map_val: impl Fn(&str) -> Option<UrlSslMode>,
) -> (String, Option<UrlSslMode>) {
    let bytes = url.as_bytes();
    let mut out = String::with_capacity(url.len());
    let mut mode = None;
    let mut i = 0;
    while i < bytes.len() {
        let ws_start = i;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        out.push_str(&url[ws_start..i]);
        if i >= bytes.len() {
            break;
        }
        let key_start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'=' {
            i += 1;
        }
        let key = &url[key_start..i];
        let after_key = i;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            out.push_str(&url[key_start..i]);
            continue;
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let val_start = i;
        let (unquoted, val_end) = if i < bytes.len() && bytes[i] == b'\'' {
            i += 1;
            let mut decoded = String::new();
            while i < bytes.len() {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    let ch = url[i + 1..].chars().next().unwrap();
                    decoded.push(ch);
                    i += 1 + ch.len_utf8();
                } else if bytes[i] == b'\'' {
                    i += 1;
                    break;
                } else {
                    let ch = url[i..].chars().next().unwrap();
                    decoded.push(ch);
                    i += ch.len_utf8();
                }
            }
            (decoded, i)
        } else {
            let mut decoded = String::new();
            while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    let ch = url[i + 1..].chars().next().unwrap();
                    decoded.push(ch);
                    i += 1 + ch.len_utf8();
                } else {
                    let ch = url[i..].chars().next().unwrap();
                    decoded.push(ch);
                    i += ch.len_utf8();
                }
            }
            (decoded, i)
        };
        if key == "sslmode" {
            if let Some(parsed) = map_val(&unquoted) {
                mode = Some(parsed);
                if matches!(parsed, UrlSslMode::VerifyCa | UrlSslMode::VerifyFull) {
                    out.push_str(&url[key_start..val_start]);
                    out.push_str("require");
                    continue;
                }
            }
        }
        let _ = after_key;
        out.push_str(&url[key_start..val_end]);
    }
    (out, mode)
}

fn parse_url_ssl_mode(url: &str) -> (String, Option<UrlSslMode>) {
    let mut mode = None;
    let map_val = |v: &str| match v {
        "disable" => Some(UrlSslMode::Disable),
        "prefer" => Some(UrlSslMode::Prefer),
        "require" => Some(UrlSslMode::Require),
        "verify-ca" => Some(UrlSslMode::VerifyCa),
        "verify-full" => Some(UrlSslMode::VerifyFull),
        _ => None,
    };
    if url.starts_with("postgres://") || url.starts_with("postgresql://") {
        if let Some((base, query)) = url.split_once('?') {
            let mut rewritten = Vec::new();
            for pair in query.split('&') {
                if let Some((k, v)) = pair.split_once('=') {
                    if k == "sslmode" {
                        if let Some(parsed) = map_val(v) {
                            mode = Some(parsed);
                            if matches!(parsed, UrlSslMode::VerifyCa | UrlSslMode::VerifyFull) {
                                rewritten.push("sslmode=require".to_owned());
                                continue;
                            }
                        }
                    }
                }
                rewritten.push(pair.to_owned());
            }
            return (format!("{base}?{}", rewritten.join("&")), mode);
        }
        return (url.to_owned(), None);
    }
    parse_keyword_ssl_mode(url, map_val)
}

impl Pool {
    pub fn new(url: &str, options: PoolOptions) -> Result<Self, PostgresError> {
        if options.size == 0 {
            return Err(PostgresError::Invalid(
                "pool size must be at least 1".into(),
            ));
        }
        let (parsed_url, url_ssl) = parse_url_ssl_mode(url);
        let mut config: Config = parsed_url
            .parse()
            .map_err(|error: tokio_postgres::Error| PostgresError::Invalid(error.to_string()))?;
        config.connect_timeout(options.connect_timeout);
        let tls = match options.tls {
            TlsMode::Prefer => {
                if config.get_ssl_mode() == SslMode::Disable || url_ssl == Some(UrlSslMode::Disable)
                {
                    if options.root_ca_pem.is_some() {
                        return Err(PostgresError::Invalid(
                            "root_ca_pem cannot be combined with sslmode=disable".into(),
                        ));
                    }
                    config.ssl_mode(SslMode::Disable);
                    None
                } else {
                    let require_tls = options.root_ca_pem.is_some()
                        || config.get_ssl_mode() == SslMode::Require
                        || matches!(
                            url_ssl,
                            Some(
                                UrlSslMode::Require | UrlSslMode::VerifyCa | UrlSslMode::VerifyFull
                            )
                        );
                    let verify_certs = options.root_ca_pem.is_some()
                        || matches!(url_ssl, Some(UrlSslMode::VerifyCa | UrlSslMode::VerifyFull));
                    config.ssl_mode(if require_tls {
                        SslMode::Require
                    } else {
                        SslMode::Prefer
                    });
                    Some(MakeRustlsConnect::new(
                        options.root_ca_pem.as_deref(),
                        verify_certs,
                    )?)
                }
            }
            TlsMode::Require => {
                if config.get_ssl_mode() == SslMode::Disable || url_ssl == Some(UrlSslMode::Disable)
                {
                    return Err(PostgresError::Invalid(
                        "plaintext sslmode=disable requires explicit TlsMode::Disable".into(),
                    ));
                }
                let verify_certs = options.root_ca_pem.is_some()
                    || !matches!(url_ssl, Some(UrlSslMode::Prefer | UrlSslMode::Require));
                config.ssl_mode(SslMode::Require);
                Some(MakeRustlsConnect::new(
                    options.root_ca_pem.as_deref(),
                    verify_certs,
                )?)
            }
            TlsMode::Disable => None,
        };
        Ok(Self {
            inner: Arc::new(Inner {
                config,
                tls,
                connect_timeout: options.connect_timeout,
                acquire_timeout: options.acquire_timeout,
                idle: Mutex::new(Vec::new()),
                permits: Arc::new(Semaphore::new(options.size)),
                size: options.size,
                quotas: Mutex::default(),
            }),
            tenant: None,
        })
    }

    pub(crate) fn as_role(
        &self,
        role: &DeploymentRole,
        quota: Option<usize>,
    ) -> Result<Self, PostgresError> {
        self.require_cell("a deployment's pool")?;
        let quota = quota
            .map(|size| self.quota(role.name(), size))
            .transpose()?;
        Ok(Self {
            inner: Arc::clone(&self.inner),
            tenant: Some(Tenant {
                role: role.clone(),
                name: role.name().into(),
                quota,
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

    fn quota(&self, role: &str, size: usize) -> Result<Arc<Quota>, PostgresError> {
        if size == 0 || size >= self.inner.size {
            return Err(PostgresError::Invalid(format!(
                "{role}'s connection quota is {size}; it must be at least 1 and below the pool's {}",
                self.inner.size
            )));
        }
        let mut quotas = self.inner.quotas.lock().unwrap_or_else(|p| p.into_inner());
        quotas.retain(|_, quota| quota.strong_count() > 0);
        if let Some(held) = quotas.get(role).and_then(Weak::upgrade) {
            if held.size != size {
                return Err(PostgresError::Invalid(format!(
                    "{role} holds a connection quota of {}, not {size}",
                    held.size
                )));
            }
            return Ok(held);
        }
        let quota = Arc::new(Quota {
            size,
            permits: Arc::new(Semaphore::new(size)),
        });
        quotas.insert(role.to_owned(), Arc::downgrade(&quota));
        Ok(quota)
    }

    pub(crate) fn cell(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
            tenant: None,
        }
    }

    pub(crate) fn role(&self) -> Option<&DeploymentRole> {
        self.tenant.as_ref().map(|tenant| &tenant.role)
    }

    pub(crate) fn require_cell(&self, what: &str) -> Result<(), PostgresError> {
        match self.role() {
            Some(role) => Err(PostgresError::Invalid(format!(
                "{what} belongs to the cell's login role, not to {}",
                role.name()
            ))),
            None => Ok(()),
        }
    }

    async fn connect(&self) -> Result<Client, PostgresError> {
        match self.inner.tls.clone() {
            Some(connector) => {
                let (client, connection) = self.inner.config.connect(connector).await?;
                tokio::spawn(async move {
                    let _ = connection.await;
                });
                Ok(client)
            }
            None => {
                let (client, connection) = self.inner.config.connect(NoTls).await?;
                tokio::spawn(async move {
                    let _ = connection.await;
                });
                Ok(client)
            }
        }
    }

    async fn acquire_permit(
        permits: &Arc<Semaphore>,
        timeout: Duration,
    ) -> Result<OwnedSemaphorePermit, PostgresError> {
        match nessa_timer::clock::timeout(timeout, Arc::clone(permits).acquire_owned()).await {
            Ok(Ok(permit)) => Ok(permit),
            Ok(Err(_)) => Err(PostgresError::Unavailable("pool closed".into())),
            Err(_) => Err(PostgresError::Unavailable(
                "timed out waiting for a postgres connection".into(),
            )),
        }
    }

    pub async fn get(&self) -> Result<PooledClient, PostgresError> {
        let quota = match self
            .tenant
            .as_ref()
            .and_then(|tenant| tenant.quota.as_ref())
        {
            Some(quota) => Some((
                Self::acquire_permit(&quota.permits, self.inner.acquire_timeout).await?,
                Arc::clone(quota),
            )),
            None => None,
        };
        let permit = Self::acquire_permit(&self.inner.permits, self.inner.acquire_timeout).await?;
        let wanted = self.tenant.as_ref().map(|tenant| Arc::clone(&tenant.name));
        let reused = {
            let mut idle = self.inner.idle.lock().unwrap_or_else(|p| p.into_inner());
            idle.retain(|idle| !idle.client.is_closed());
            let same = idle.iter().rposition(|idle| idle.role == wanted);
            match same {
                Some(index) => Some(idle.swap_remove(index)),
                None => idle.pop(),
            }
        };
        let client = match reused {
            Some(idle) => {
                if idle.role != wanted {
                    match idle
                        .client
                        .batch_execute(&set_role(wanted.as_deref()))
                        .await
                    {
                        Ok(()) => idle.client,
                        Err(error) if is_stale_connection_error(&error) => {
                            drop(idle);
                            let fresh = self.connect().await?;
                            if wanted.is_some() {
                                fresh.batch_execute(&set_role(wanted.as_deref())).await?;
                            }
                            fresh
                        }
                        Err(error) => return Err(error.into()),
                    }
                } else {
                    idle.client
                }
            }
            None => {
                let fresh = self.connect().await?;
                if wanted.is_some() {
                    fresh.batch_execute(&set_role(wanted.as_deref())).await?;
                }
                fresh
            }
        };
        Ok(PooledClient {
            client: Some(client),
            dirty: false,
            pool: Arc::clone(&self.inner),
            _permit: Some(permit),
            _quota: quota,
        })
    }
}

fn is_stale_connection_error(error: &tokio_postgres::Error) -> bool {
    if error.is_closed() {
        return true;
    }
    let mut source = error.source();
    while let Some(cause) = source {
        if let Some(io_err) = cause.downcast_ref::<io::Error>() {
            if matches!(
                io_err.kind(),
                io::ErrorKind::BrokenPipe
                    | io::ErrorKind::ConnectionReset
                    | io::ErrorKind::ConnectionAborted
                    | io::ErrorKind::UnexpectedEof
                    | io::ErrorKind::NotConnected
            ) {
                return true;
            }
        }
        source = cause.source();
    }
    false
}

fn set_role(role: Option<&str>) -> String {
    match role {
        Some(role) => format!("SET ROLE \"{role}\""),
        None => "RESET ROLE".into(),
    }
}

pub struct PooledClient {
    client: Option<Client>,
    dirty: bool,
    pool: Arc<Inner>,
    _permit: Option<OwnedSemaphorePermit>,
    _quota: Option<(OwnedSemaphorePermit, Arc<Quota>)>,
}

impl PooledClient {
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }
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
        let Some(client) = self.client.take() else {
            return;
        };
        if self.dirty || client.is_closed() {
            return;
        }
        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let pool = Arc::clone(&self.pool);
        let permit = self._permit.take();
        let quota_permit = self._quota.take().map(|(quota_permit, _)| quota_permit);
        handle.spawn(async move {
            let _permit = permit;
            let _quota_permit = quota_permit;
            let reset = nessa_timer::clock::timeout(
                pool.connect_timeout,
                client.batch_execute("DISCARD ALL"),
            )
            .await;
            if matches!(reset, Ok(Ok(()))) && !client.is_closed() {
                let mut idle = pool.idle.lock().unwrap_or_else(|p| p.into_inner());
                if idle.len() < pool.size {
                    idle.push(Idle { client, role: None });
                }
            }
        });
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

#[cfg(test)]
#[path = "pool_tests.rs"]
mod tests;
