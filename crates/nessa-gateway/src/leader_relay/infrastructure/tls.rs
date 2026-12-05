use nessa_deployment::application::WorkloadCredentials;
use rustls::crypto::CryptoProvider;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName};
use rustls::server::WebPkiClientVerifier;
use rustls::{ClientConfig, CommonState, RootCertStore, ServerConfig};
use std::io;
use std::sync::Arc;

struct Material {
    chain: Vec<CertificateDer<'static>>,
    key: PrivateKeyDer<'static>,
    roots: Arc<RootCertStore>,
    name: ServerName<'static>,
}

fn invalid(what: &str, error: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("{what}: {error}"))
}

fn provider() -> Arc<CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

fn material(credentials: &WorkloadCredentials) -> io::Result<Material> {
    let chain = CertificateDer::pem_slice_iter(&credentials.certificate_chain_pem)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| invalid("workload certificate", error))?;
    if chain.is_empty() {
        return Err(invalid("workload certificate", "no certificate"));
    }
    let key = PrivateKeyDer::from_pem_slice(&credentials.private_key_pem)
        .map_err(|error| invalid("workload key", error))?;
    let mut roots = RootCertStore::empty();
    for root in CertificateDer::pem_slice_iter(&credentials.trust_roots_pem) {
        roots
            .add(root.map_err(|error| invalid("trust roots", error))?)
            .map_err(|error| invalid("trust roots", error))?;
    }
    if roots.is_empty() {
        return Err(invalid("trust roots", "no certificate"));
    }
    let name = ServerName::try_from(credentials.peer_name.clone())
        .map_err(|error| invalid("peer name", error))?;
    Ok(Material {
        chain,
        key,
        roots: Arc::new(roots),
        name,
    })
}

pub(super) struct Accepting {
    pub(super) config: Arc<ServerConfig>,
    pub(super) name: ServerName<'static>,
}

pub(super) fn accepting(credentials: &WorkloadCredentials) -> io::Result<Accepting> {
    let material = material(credentials)?;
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

pub(super) struct Dialing {
    pub(super) config: Arc<ClientConfig>,
    pub(super) name: ServerName<'static>,
}

pub(super) fn dialing(credentials: &WorkloadCredentials) -> io::Result<Dialing> {
    let material = material(credentials)?;
    let config = ClientConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .map_err(|error| invalid("protocol versions", error))?
        .with_root_certificates(material.roots)
        .with_client_auth_cert(material.chain, material.key)
        .map_err(|error| invalid("workload certificate", error))?;
    Ok(Dialing {
        config: Arc::new(config),
        name: material.name,
    })
}

pub(super) fn peer_is_named(state: &CommonState, name: &ServerName<'_>) -> bool {
    let Some(leaf) = state.peer_certificates().and_then(|chain| chain.first()) else {
        return false;
    };
    webpki::EndEntityCert::try_from(leaf)
        .and_then(|leaf| leaf.verify_is_valid_for_subject_name(name))
        .is_ok()
}
