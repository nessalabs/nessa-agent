use crate::domain::{AuthorityTlsRoots, Digest};
use nessa_deployment::application::WorkloadCredentials;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::client::WebPkiServerVerifier;
use rustls::crypto::{verify_tls12_signature, verify_tls13_signature, CryptoProvider};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::server::WebPkiClientVerifier;
use rustls::{
    CertificateError, ClientConfig, CommonState, DigitallySignedStruct, DistinguishedName,
    Error as TlsError, RootCertStore, ServerConfig, SignatureScheme,
};
use sha2::{Digest as Sha2Digest, Sha256};
use std::fmt;
use std::io;
use std::sync::Arc;
use x509_parser::prelude::{FromDer, X509Certificate};

const CLIENT_NAME: &str = "nessa-organization";

struct PeerMaterial {
    chain: Vec<CertificateDer<'static>>,
    key: PrivateKeyDer<'static>,
    roots: Arc<RootCertStore>,
    name: ServerName<'static>,
}

fn invalid(what: &str, error: impl fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("{what}: {error}"))
}

fn provider() -> Arc<CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

fn peer_material(credentials: &WorkloadCredentials) -> io::Result<PeerMaterial> {
    let chain = CertificateDer::pem_slice_iter(&credentials.certificate_chain_pem)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| invalid("workload certificate", error))?;
    if chain.is_empty() {
        return Err(invalid("workload certificate", "no certificate"));
    }
    let key = PrivateKeyDer::from_pem_slice(&credentials.private_key_pem)
        .map_err(|error| invalid("workload key", error))?;
    let mut store = RootCertStore::empty();
    for root in CertificateDer::pem_slice_iter(&credentials.trust_roots_pem) {
        let root = root.map_err(|error| invalid("trust roots", error))?;
        store
            .add(root)
            .map_err(|error| invalid("trust roots", error))?;
    }
    if store.is_empty() {
        return Err(invalid("trust roots", "no certificate"));
    }
    let name = ServerName::try_from(credentials.peer_name.clone())
        .map_err(|error| invalid("peer name", error))?;
    Ok(PeerMaterial {
        chain,
        key,
        roots: Arc::new(store),
        name,
    })
}

pub fn spki_sha256(cert: &CertificateDer<'_>) -> io::Result<Digest> {
    let (_, parsed) = X509Certificate::from_der(cert.as_ref())
        .map_err(|error| invalid("x509 certificate", error))?;
    let digest: Digest = Sha256::digest(parsed.subject_pki.raw).into();
    Ok(digest)
}

pub fn leaf_spki_sha256(state: &CommonState) -> Option<Digest> {
    let leaf = state.peer_certificates().and_then(|chain| chain.first())?;
    spki_sha256(leaf).ok()
}

pub fn peer_is_named(state: &CommonState, name: &ServerName<'_>) -> bool {
    let Some(leaf) = state.peer_certificates().and_then(|chain| chain.first()) else {
        return false;
    };
    webpki::EndEntityCert::try_from(leaf)
        .and_then(|leaf| leaf.verify_is_valid_for_subject_name(name))
        .is_ok()
}

#[derive(Clone)]
pub struct TlsRootPins {
    read: Arc<dyn Fn() -> AuthorityTlsRoots + Send + Sync>,
}

impl fmt::Debug for TlsRootPins {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TlsRootPins")
            .field("roots", &self.current())
            .finish()
    }
}

impl TlsRootPins {
    pub fn fixed(roots: AuthorityTlsRoots) -> Self {
        Self {
            read: Arc::new(move || roots.clone()),
        }
    }

    pub fn single(root: Digest) -> Self {
        Self::fixed(AuthorityTlsRoots::single(root))
    }

    pub fn dynamic(read: impl Fn() -> AuthorityTlsRoots + Send + Sync + 'static) -> Self {
        Self {
            read: Arc::new(read),
        }
    }

    pub fn current(&self) -> AuthorityTlsRoots {
        (self.read)()
    }

    pub fn contains(&self, digest: &Digest) -> bool {
        self.current().contains(digest)
    }
}

pub struct Accepting {
    pub config: Arc<ServerConfig>,
    pub name: ServerName<'static>,
}

pub fn accepting(credentials: &WorkloadCredentials) -> io::Result<Accepting> {
    let material = peer_material(credentials)?;
    let verifier = WebPkiClientVerifier::builder_with_provider(material.roots, provider())
        .build()
        .map_err(|error| invalid("client verifier", error))?;
    let config = ServerConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .map_err(|error| invalid("protocol versions", error))?
        .with_client_cert_verifier(verifier)
        .with_single_cert(material.chain, material.key)
        .map_err(|error| invalid("workload certificate", error))?;
    Ok(Accepting {
        config: Arc::new(config),
        name: material.name,
    })
}

pub fn root_spki_sha256(pem: &[u8]) -> io::Result<Digest> {
    let certs = CertificateDer::pem_slice_iter(pem)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| invalid("root certificate", error))?;
    let Some(root) = certs.last() else {
        return Err(invalid("root certificate", "no certificate"));
    };
    spki_sha256(root)
}

pub fn accepting_any_client(
    serving_chain_pem: &[u8],
    serving_key_pem: &[u8],
) -> io::Result<(Arc<ServerConfig>, Digest)> {
    let chain = CertificateDer::pem_slice_iter(serving_chain_pem)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| invalid("serving certificate", error))?;
    let Some(root) = chain.last() else {
        return Err(invalid("serving certificate", "no certificate"));
    };
    let root_spki = spki_sha256(root)?;
    let key = PrivateKeyDer::from_pem_slice(serving_key_pem)
        .map_err(|error| invalid("serving key", error))?;
    let config = ServerConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .map_err(|error| invalid("protocol versions", error))?
        .with_client_cert_verifier(Arc::new(AnyClient {
            provider: provider(),
        }))
        .with_single_cert(chain, key)
        .map_err(|error| invalid("serving certificate", error))?;
    Ok((Arc::new(config), root_spki))
}

#[derive(Debug)]
struct AnyClient {
    provider: Arc<CryptoProvider>,
}

impl ClientCertVerifier for AnyClient {
    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }

    fn verify_client_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: UnixTime,
    ) -> Result<ClientCertVerified, TlsError> {
        spki_sha256(end_entity)
            .map(|_| ClientCertVerified::assertion())
            .map_err(|_| TlsError::InvalidCertificate(CertificateError::BadEncoding))
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

pub struct DialingPeer {
    pub config: Arc<ClientConfig>,
    pub name: ServerName<'static>,
}

pub fn dialing(credentials: &WorkloadCredentials) -> io::Result<DialingPeer> {
    let material = peer_material(credentials)?;
    let config = ClientConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .map_err(|error| invalid("protocol versions", error))?
        .with_root_certificates(material.roots)
        .with_client_auth_cert(material.chain, material.key)
        .map_err(|error| invalid("workload certificate", error))?;
    Ok(DialingPeer {
        config: Arc::new(config),
        name: material.name,
    })
}

pub struct Dialing {
    pub config: Arc<ClientConfig>,
    pub leaf_spki_sha256: Digest,
}

pub fn dialing_pinned(pins: TlsRootPins) -> io::Result<Dialing> {
    let rcgen::CertifiedKey { cert, signing_key } =
        rcgen::generate_simple_self_signed([CLIENT_NAME.to_owned()])
            .map_err(|error| invalid("client certificate", error))?;
    let leaf = cert.der().clone();
    let leaf_spki_sha256 = spki_sha256(&leaf)?;
    let key = PrivateKeyDer::Pkcs8(signing_key.serialize_der().into());
    let verifier = Arc::new(PinnedRootVerifier {
        pins,
        provider: provider(),
    });
    let config = ClientConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .map_err(|error| invalid("protocol versions", error))?
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_client_auth_cert(vec![leaf], key)
        .map_err(|error| invalid("client certificate", error))?;
    Ok(Dialing {
        config: Arc::new(config),
        leaf_spki_sha256,
    })
}

struct PinnedRootVerifier {
    pins: TlsRootPins,
    provider: Arc<CryptoProvider>,
}

impl fmt::Debug for PinnedRootVerifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PinnedRootVerifier")
            .field("pins", &self.pins)
            .finish()
    }
}

impl ServerCertVerifier for PinnedRootVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, TlsError> {
        let current = self.pins.current();
        let mut store = RootCertStore::empty();
        for cert in intermediates.iter().chain(std::iter::once(end_entity)) {
            if let Ok(digest) = spki_sha256(cert) {
                if current.contains(&digest) {
                    let _ = store.add(cert.clone().into_owned());
                }
            }
        }
        if store.is_empty() {
            return Err(TlsError::InvalidCertificate(
                CertificateError::UnknownIssuer,
            ));
        }
        let verifier =
            WebPkiServerVerifier::builder_with_provider(Arc::new(store), self.provider.clone())
                .build()
                .map_err(|_| TlsError::InvalidCertificate(CertificateError::UnknownIssuer))?;
        let wall = nessa_timer::clock::wall_now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        verifier.verify_server_cert(
            end_entity,
            intermediates,
            server_name,
            ocsp_response,
            UnixTime::since_unix_epoch(wall),
        )
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}
