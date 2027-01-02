use nessa_deployment_core::DeploymentId;
use std::future::Future;
use std::io;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use hyper_util::rt::{TokioExecutor, TokioIo};
use hyper_util::server::conn::auto;
use hyper_util::service::TowerToHyperService;
use rustls::client::danger::HandshakeSignatureValid;
use rustls::crypto::CryptoProvider;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::server::{ClientHello, ResolvesServerCert, WebPkiClientVerifier};
use rustls::sign::CertifiedKey;
use rustls::{
    DigitallySignedStruct, DistinguishedName, Error as TlsError, RootCertStore, ServerConfig,
    SignatureScheme,
};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::TlsAcceptor;
use x509_parser::extensions::GeneralName;
use x509_parser::prelude::{FromDer, X509Certificate};
use zeroize::Zeroizing;

use crate::application::proxy::now_ms;
use crate::application::Egress;

pub const HANDSHAKE_WITHIN: Duration = Duration::from_secs(10);

pub struct ServerCertificate {
    pub chain_pem: String,
    pub key_pem: Zeroizing<String>,
    pub not_after_ms: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RetiringClientRoot {
    pub cert_pem: String,
    pub expires_at_secs: u64,
}

pub type IssueServer = Arc<dyn Fn() -> io::Result<ServerCertificate> + Send + Sync>;

fn invalid(what: &str, error: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("{what}: {error}"))
}

fn provider() -> Arc<CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

fn build_client_verifier(root_pem: &str) -> io::Result<Arc<dyn ClientCertVerifier>> {
    let mut roots = RootCertStore::empty();
    for root in CertificateDer::pem_slice_iter(root_pem.as_bytes()) {
        roots
            .add(root.map_err(|error| invalid("workload root", error))?)
            .map_err(|error| invalid("workload root", error))?;
    }
    if roots.is_empty() {
        return Err(invalid("workload root", "no certificate"));
    }
    WebPkiClientVerifier::builder_with_provider(Arc::new(roots), provider())
        .build()
        .map_err(|error| invalid("client verifier", error))
}

#[derive(Debug)]
struct ExpiringClientCertVerifier {
    current: Arc<dyn ClientCertVerifier>,
    retiring: Option<(Arc<dyn ClientCertVerifier>, u64)>,
    hints: Vec<DistinguishedName>,
}

impl ExpiringClientCertVerifier {
    fn new(
        current: Arc<dyn ClientCertVerifier>,
        retiring: Option<(Arc<dyn ClientCertVerifier>, u64)>,
    ) -> Self {
        let mut hints = current.root_hint_subjects().to_vec();
        if let Some((retiring_verifier, _)) = &retiring {
            hints.extend_from_slice(retiring_verifier.root_hint_subjects());
        }
        Self {
            current,
            retiring,
            hints,
        }
    }
}

impl ClientCertVerifier for ExpiringClientCertVerifier {
    fn offer_client_auth(&self) -> bool {
        self.current.offer_client_auth()
    }

    fn client_auth_mandatory(&self) -> bool {
        self.current.client_auth_mandatory()
    }

    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &self.hints
    }

    fn verify_client_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        now: UnixTime,
    ) -> Result<ClientCertVerified, TlsError> {
        match self
            .current
            .verify_client_cert(end_entity, intermediates, now)
        {
            Ok(verified) => Ok(verified),
            Err(current_err) => {
                if let Some((retiring_verifier, expires_at_secs)) = &self.retiring {
                    let wall_secs = nessa_timer::clock::wall_now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |elapsed| elapsed.as_secs());
                    if wall_secs < *expires_at_secs {
                        return retiring_verifier.verify_client_cert(
                            end_entity,
                            intermediates,
                            now,
                        );
                    }
                }
                Err(current_err)
            }
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        self.current.verify_tls12_signature(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        self.current.verify_tls13_signature(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.current.supported_verify_schemes()
    }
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
        Self::new_with_retiring_root(issue, client_root_pem, None, deployment)
    }

    pub fn new_with_retiring_root(
        issue: IssueServer,
        client_root_pem: &str,
        retiring: Option<RetiringClientRoot>,
        deployment: &str,
    ) -> io::Result<Self> {
        let current_verifier = build_client_verifier(client_root_pem)?;
        let verifier: Arc<dyn ClientCertVerifier> = match retiring {
            Some(retiring) => {
                let retiring_verifier = build_client_verifier(&retiring.cert_pem)?;
                Arc::new(ExpiringClientCertVerifier::new(
                    current_verifier,
                    Some((retiring_verifier, retiring.expires_at_secs)),
                ))
            }
            None => current_verifier,
        };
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
    DeploymentId::of_sandbox_name(name)
        .filter(|named| named.as_str() == deployment)
        .map(|_| name.to_owned())
}
