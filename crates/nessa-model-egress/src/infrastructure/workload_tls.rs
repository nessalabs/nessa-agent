use std::future::Future;
use std::io;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use hyper_util::rt::{TokioExecutor, TokioIo};
use hyper_util::server::conn::auto;
use hyper_util::service::TowerToHyperService;
use rustls::crypto::CryptoProvider;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::server::{ClientHello, ResolvesServerCert, WebPkiClientVerifier};
use rustls::sign::CertifiedKey;
use rustls::{RootCertStore, ServerConfig};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::TlsAcceptor;
use x509_parser::extensions::GeneralName;
use x509_parser::prelude::{FromDer, X509Certificate};
use zeroize::Zeroizing;

use crate::application::proxy::now_ms;
use crate::application::token::workload_deployment;
use crate::application::Egress;

pub const HANDSHAKE_WITHIN: Duration = Duration::from_secs(10);

pub struct ServerCertificate {
    pub chain_pem: String,
    pub key_pem: Zeroizing<String>,
    pub not_after_ms: u64,
}

pub type IssueServer = Arc<dyn Fn() -> io::Result<ServerCertificate> + Send + Sync>;

fn invalid(what: &str, error: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("{what}: {error}"))
}

fn provider() -> Arc<CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

fn certified(issued: &ServerCertificate) -> io::Result<Arc<CertifiedKey>> {
    let chain = CertificateDer::pem_slice_iter(issued.chain_pem.as_bytes())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| invalid("egress certificate", error))?;
    if chain.is_empty() {
        return Err(invalid("egress certificate", "no certificate"));
    }
    let key = PrivateKeyDer::from_pem_slice(issued.key_pem.as_bytes())
        .map_err(|error| invalid("egress key", error))?;
    let key = provider()
        .key_provider
        .load_private_key(key)
        .map_err(|error| invalid("egress key", error))?;
    Ok(Arc::new(CertifiedKey::new(chain, key)))
}

struct Current {
    key: Arc<CertifiedKey>,
    renew_at_ms: u64,
}

struct Renewing {
    issue: IssueServer,
    current: Mutex<Current>,
}

impl std::fmt::Debug for Renewing {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Renewing")
    }
}

fn renew_at(not_after_ms: u64) -> u64 {
    let now = now_ms();
    now.saturating_add(not_after_ms.saturating_sub(now) / 2)
}

impl ResolvesServerCert for Renewing {
    fn resolve(&self, _hello: ClientHello<'_>) -> Option<Arc<CertifiedKey>> {
        let mut current = self.current.lock().ok()?;
        if now_ms() >= current.renew_at_ms {
            match (self.issue)().and_then(|issued| Ok((certified(&issued)?, issued.not_after_ms))) {
                Ok((key, not_after_ms)) => {
                    *current = Current {
                        key,
                        renew_at_ms: renew_at(not_after_ms),
                    };
                }
                Err(error) => {
                    tracing::warn!(%error, "the egress server certificate was not renewed");
                }
            }
        }
        Some(current.key.clone())
    }
}

pub struct WorkloadListener {
    config: Arc<ServerConfig>,
    deployment: String,
}

impl WorkloadListener {
    pub fn new(issue: IssueServer, client_root_pem: &str, deployment: &str) -> io::Result<Self> {
        let mut roots = RootCertStore::empty();
        for root in CertificateDer::pem_slice_iter(client_root_pem.as_bytes()) {
            roots
                .add(root.map_err(|error| invalid("workload root", error))?)
                .map_err(|error| invalid("workload root", error))?;
        }
        if roots.is_empty() {
            return Err(invalid("workload root", "no certificate"));
        }
        let verifier = WebPkiClientVerifier::builder_with_provider(Arc::new(roots), provider())
            .build()
            .map_err(|error| invalid("client verifier", error))?;
        let issued = issue()?;
        let current = Current {
            key: certified(&issued)?,
            renew_at_ms: renew_at(issued.not_after_ms),
        };
        let mut config = ServerConfig::builder_with_provider(provider())
            .with_safe_default_protocol_versions()
            .map_err(|error| invalid("protocol versions", error))?
            .with_client_cert_verifier(verifier)
            .with_cert_resolver(Arc::new(Renewing {
                issue,
                current: Mutex::new(current),
            }));
        config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
        Ok(Self {
            config: Arc::new(config),
            deployment: deployment.to_owned(),
        })
    }

    pub async fn serve(
        self,
        listener: TcpListener,
        egress: Arc<Egress>,
        shutdown: impl Future<Output = ()> + Send + 'static,
    ) -> io::Result<()> {
        let listening = Arc::new(self);
        tokio::pin!(shutdown);
        loop {
            tokio::select! {
                () = &mut shutdown => return Ok(()),
                accepted = listener.accept() => match accepted {
                    Ok((stream, _)) => {
                        tokio::spawn(Arc::clone(&listening).answer(stream, egress.clone()));
                    }
                    Err(error) => {
                        tracing::warn!(%error, "egress workload accept failed");
                        nessa_timer::clock::sleep(Duration::from_millis(100)).await;
                    }
                },
            }
        }
    }

    async fn answer(self: Arc<Self>, stream: TcpStream, egress: Arc<Egress>) {
        let acceptor = TlsAcceptor::from(self.config.clone());
        let accepted = tokio::select! {
            accepted = acceptor.accept(stream) => Ok(accepted),
            () = nessa_timer::clock::sleep(HANDSHAKE_WITHIN) => Err(()),
        };
        let tls = match accepted {
            Ok(Ok(tls)) => tls,
            Ok(Err(error)) => {
                tracing::info!(%error, "egress workload handshake refused");
                return;
            }
            Err(_) => {
                tracing::info!("egress workload handshake took too long");
                return;
            }
        };
        let leaf = tls
            .get_ref()
            .1
            .peer_certificates()
            .and_then(|chain| chain.first())
            .map(|leaf| leaf.as_ref().to_vec());
        let Some(peer) = leaf.and_then(|leaf| workload_peer(&leaf, &self.deployment)) else {
            tracing::info!("egress workload certificate names no sandbox of this deployment");
            return;
        };
        let router = super::http::router(egress, peer);
        let served = auto::Builder::new(TokioExecutor::new())
            .serve_connection(TokioIo::new(tls), TowerToHyperService::new(router))
            .await;
        if let Err(error) = served {
            tracing::debug!(%error, "egress workload connection ended");
        }
    }
}

pub fn workload_peer(leaf: &[u8], deployment: &str) -> Option<String> {
    let (_, certificate) = X509Certificate::from_der(leaf).ok()?;
    let names = certificate.subject_alternative_name().ok()??;
    let mut dns = names
        .value
        .general_names
        .iter()
        .filter_map(|name| match name {
            GeneralName::DNSName(name) => Some(*name),
            _ => None,
        });
    let (Some(name), None) = (dns.next(), dns.next()) else {
        return None;
    };
    (!name.starts_with("local:") && workload_deployment(name) == Some(deployment))
        .then(|| name.to_owned())
}
