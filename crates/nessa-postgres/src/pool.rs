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

mod tls {
    use crate::PostgresError;
    use rustls::{
        client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
        crypto::{verify_tls12_signature, verify_tls13_signature, CryptoProvider},
        pki_types::{pem::PemObject, CertificateDer, ServerName, UnixTime},
        ClientConfig, DigitallySignedStruct, RootCertStore, SignatureScheme,
    };
    use sha2::{Digest, Sha256};
    use std::{
        future::Future,
        io,
        pin::Pin,
        sync::Arc,
        task::{Context, Poll},
    };
    use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
    use tokio_postgres::tls::{ChannelBinding, MakeTlsConnect, TlsConnect, TlsStream};
    use tokio_rustls::TlsConnector;

    /// Transport security mode for Postgres connections.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub enum TlsMode {
        /// Require TLS (honoring `sslmode=prefer`/`require`/`verify-ca`/`verify-full`;
        /// rejecting `sslmode=disable`).
        #[default]
        Require,
        /// Explicit plaintext opt-in for local development and tests only.
        Disable,
    }

    #[derive(Debug)]
    struct NoCertificateVerification(Arc<CryptoProvider>);

    impl ServerCertVerifier for NoCertificateVerification {
        fn verify_server_cert(
            &self,
            _end_entity: &CertificateDer<'_>,
            _intermediates: &[CertificateDer<'_>],
            _server_name: &ServerName<'_>,
            _ocsp_response: &[u8],
            _now: UnixTime,
        ) -> Result<ServerCertVerified, rustls::Error> {
            Ok(ServerCertVerified::assertion())
        }

        fn verify_tls12_signature(
            &self,
            message: &[u8],
            cert: &CertificateDer<'_>,
            dss: &DigitallySignedStruct,
        ) -> Result<HandshakeSignatureValid, rustls::Error> {
            verify_tls12_signature(
                message,
                cert,
                dss,
                &self.0.signature_verification_algorithms,
            )
        }

        fn verify_tls13_signature(
            &self,
            message: &[u8],
            cert: &CertificateDer<'_>,
            dss: &DigitallySignedStruct,
        ) -> Result<HandshakeSignatureValid, rustls::Error> {
            verify_tls13_signature(
                message,
                cert,
                dss,
                &self.0.signature_verification_algorithms,
            )
        }

        fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
            self.0.signature_verification_algorithms.supported_schemes()
        }
    }

    #[derive(Clone)]
    pub(super) struct MakeRustlsConnect {
        config: Arc<ClientConfig>,
        #[cfg(test)]
        verifies_cert: bool,
    }

    impl MakeRustlsConnect {
        pub(super) fn new(
            root_ca_pem: Option<&[u8]>,
            verify_certs: bool,
        ) -> Result<Self, PostgresError> {
            let provider = Arc::new(rustls::crypto::ring::default_provider());
            let builder = ClientConfig::builder_with_provider(Arc::clone(&provider))
                .with_safe_default_protocol_versions()
                .map_err(|error| {
                    PostgresError::Invalid(format!("invalid TLS protocol config: {error}"))
                })?;
            let config = if verify_certs {
                let mut roots = RootCertStore::empty();
                roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
                if let Some(pem) = root_ca_pem {
                    let mut added = 0usize;
                    for parsed in CertificateDer::pem_slice_iter(pem) {
                        let cert = parsed.map_err(|error| {
                            PostgresError::Invalid(format!("invalid postgres root CA PEM: {error}"))
                        })?;
                        roots.add(cert).map_err(|error| {
                            PostgresError::Invalid(format!(
                                "unusable postgres root CA certificate: {error}"
                            ))
                        })?;
                        added += 1;
                    }
                    if added == 0 {
                        return Err(PostgresError::Invalid(
                            "postgres root CA PEM contained no certificates".into(),
                        ));
                    }
                }
                builder.with_root_certificates(roots).with_no_client_auth()
            } else {
                builder
                    .dangerous()
                    .with_custom_certificate_verifier(Arc::new(NoCertificateVerification(provider)))
                    .with_no_client_auth()
            };
            Ok(Self {
                config: Arc::new(config),
                #[cfg(test)]
                verifies_cert: verify_certs,
            })
        }

        #[cfg(test)]
        pub(super) fn verifies_cert(&self) -> bool {
            self.verifies_cert
        }
    }

    impl<S> MakeTlsConnect<S> for MakeRustlsConnect
    where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        type Stream = RustlsStream<S>;
        type TlsConnect = RustlsConnect;
        type Error = io::Error;

        fn make_tls_connect(&mut self, hostname: &str) -> Result<Self::TlsConnect, Self::Error> {
            let domain = ServerName::try_from(hostname.to_owned()).map_err(|error| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("invalid postgres TLS hostname '{hostname}': {error}"),
                )
            })?;
            Ok(RustlsConnect {
                connector: TlsConnector::from(Arc::clone(&self.config)),
                domain,
            })
        }
    }

    pub(super) struct RustlsConnect {
        connector: TlsConnector,
        domain: ServerName<'static>,
    }

    impl<S> TlsConnect<S> for RustlsConnect
    where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        type Stream = RustlsStream<S>;
        type Error = io::Error;
        type Future = Pin<Box<dyn Future<Output = Result<Self::Stream, Self::Error>> + Send>>;

        fn connect(self, stream: S) -> Self::Future {
            Box::pin(async move {
                let tls = self.connector.connect(self.domain, stream).await?;
                Ok(RustlsStream(tls))
            })
        }
    }

    pub(super) struct RustlsStream<S>(tokio_rustls::client::TlsStream<S>);

    impl<S> AsyncRead for RustlsStream<S>
    where
        S: AsyncRead + AsyncWrite + Unpin,
    {
        fn poll_read(
            mut self: Pin<&mut Self>,
            cx: &mut Context<'_>,
            buf: &mut ReadBuf<'_>,
        ) -> Poll<io::Result<()>> {
            Pin::new(&mut self.0).poll_read(cx, buf)
        }
    }

    impl<S> AsyncWrite for RustlsStream<S>
    where
        S: AsyncRead + AsyncWrite + Unpin,
    {
        fn poll_write(
            mut self: Pin<&mut Self>,
            cx: &mut Context<'_>,
            buf: &[u8],
        ) -> Poll<io::Result<usize>> {
            Pin::new(&mut self.0).poll_write(cx, buf)
        }

        fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
            Pin::new(&mut self.0).poll_flush(cx)
        }

        fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
            Pin::new(&mut self.0).poll_shutdown(cx)
        }
    }

    impl<S> TlsStream for RustlsStream<S>
    where
        S: AsyncRead + AsyncWrite + Unpin + Send,
    {
        fn channel_binding(&self) -> ChannelBinding {
            let Some(cert) = self
                .0
                .get_ref()
                .1
                .peer_certificates()
                .and_then(|c| c.first())
            else {
                return ChannelBinding::none();
            };
            let digest = Sha256::digest(cert.as_ref());
            ChannelBinding::tls_server_end_point(digest.to_vec())
        }
    }
}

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
            tls: TlsMode::Require,
            root_ca_pem: None,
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
    if !url.contains("://") {
        let mut rewritten = Vec::new();
        for token in url.split_whitespace() {
            if let Some((k, v)) = token.split_once('=') {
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
            rewritten.push(token.to_owned());
        }
        return (rewritten.join(" "), mode);
    }
    (url.to_owned(), None)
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
            TlsMode::Require => {
                if config.get_ssl_mode() == SslMode::Disable
                    || url_ssl == Some(UrlSslMode::Disable)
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
    /// Marks this connection as dirty so it is closed rather than returned to the idle pool.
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
        let quota = self._quota.take();
        handle.spawn(async move {
            let _permit = permit;
            let _quota = quota;
            // DISCARD ALL resets session state and fails inside any open transaction block,
            // causing dirty/in-tx connections to be closed instead of returned to the idle pool.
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
mod tests {
    use super::*;

    #[test]
    fn default_pool_requires_tls_and_rejects_sslmode_disable() {
        let options = PoolOptions::default();
        assert_eq!(options.tls, TlsMode::Require);
        assert!(options.acquire_timeout > Duration::ZERO);

        let err = Pool::new(
            "postgres://user:pass@127.0.0.1:5432/db?sslmode=disable",
            PoolOptions::default(),
        )
        .err()
        .expect("sslmode=disable must be rejected when TlsMode::Require is active");
        assert!(matches!(err, PostgresError::Invalid(_)));

        let tls_pool = Pool::new(
            "postgres://user:pass@db.example.com:5432/db",
            PoolOptions::default(),
        )
        .expect("default TLS pool should construct");
        assert_eq!(tls_pool.inner.config.get_ssl_mode(), SslMode::Require);
        assert!(tls_pool.inner.tls.is_some());

        let local_pool = Pool::new(
            "postgres://user:pass@127.0.0.1:5432/db?sslmode=disable",
            PoolOptions {
                tls: TlsMode::Disable,
                ..PoolOptions::default()
            },
        )
        .expect("explicit TlsMode::Disable should allow local plaintext");
        assert!(local_pool.inner.tls.is_none());
    }

    #[test]
    fn invalid_root_ca_pem_is_rejected() {
        let err = Pool::new(
            "postgres://user:pass@db.example.com:5432/db",
            PoolOptions {
                root_ca_pem: Some(b"not a pem certificate".to_vec()),
                ..PoolOptions::default()
            },
        )
        .err()
        .expect("empty/invalid PEM must be rejected");
        assert!(matches!(err, PostgresError::Invalid(_)));
    }

    #[tokio::test]
    async fn acquire_permit_times_out_when_pool_is_exhausted() {
        let pool = Pool::new(
            "postgres://user:pass@127.0.0.1:5432/db",
            PoolOptions {
                size: 1,
                acquire_timeout: Duration::from_millis(25),
                tls: TlsMode::Disable,
                ..PoolOptions::default()
            },
        )
        .unwrap();
        let _held = Arc::clone(&pool.inner.permits)
            .acquire_owned()
            .await
            .unwrap();
        let err = pool.get().await.err().expect("exhausted pool must time out");
        assert!(matches!(err, PostgresError::Unavailable(_)));
    }

    #[test]
    fn sslmode_prefer_and_verify_modes_configure_tls_verification_correctly() {
        let prefer = Pool::new(
            "postgres://user:pass@127.0.0.1:5432/db?sslmode=prefer",
            PoolOptions::default(),
        )
        .expect("sslmode=prefer should construct");
        assert_eq!(prefer.inner.config.get_ssl_mode(), SslMode::Require);
        assert!(!prefer.inner.tls.as_ref().unwrap().verifies_cert());

        let require = Pool::new(
            "postgres://user:pass@db.example.com:5432/db?sslmode=require",
            PoolOptions::default(),
        )
        .expect("sslmode=require should construct");
        assert_eq!(require.inner.config.get_ssl_mode(), SslMode::Require);
        assert!(!require.inner.tls.as_ref().unwrap().verifies_cert());

        for mode in ["verify-ca", "verify-full"] {
            let verified = Pool::new(
                &format!("postgres://user:pass@db.example.com:5432/db?sslmode={mode}"),
                PoolOptions::default(),
            )
            .expect("verify mode should construct");
            assert_eq!(verified.inner.config.get_ssl_mode(), SslMode::Require);
            assert!(verified.inner.tls.as_ref().unwrap().verifies_cert());
        }
    }

    #[test]
    fn default_tls_verifies_certs_and_prefer_does_not_downgrade_to_plaintext() {
        let default_pool = Pool::new(
            "postgres://user:pass@db.example.com:5432/db",
            PoolOptions::default(),
        )
        .expect("default URL without sslmode should construct");
        assert_eq!(default_pool.inner.config.get_ssl_mode(), SslMode::Require);
        assert!(default_pool.inner.tls.as_ref().unwrap().verifies_cert());

        let prefer_pool = Pool::new(
            "postgres://user:pass@db.example.com:5432/db?sslmode=prefer",
            PoolOptions::default(),
        )
        .expect("sslmode=prefer under TlsMode::Require should construct");
        assert_eq!(prefer_pool.inner.config.get_ssl_mode(), SslMode::Require);
        assert!(!prefer_pool.inner.tls.as_ref().unwrap().verifies_cert());
    }
}
