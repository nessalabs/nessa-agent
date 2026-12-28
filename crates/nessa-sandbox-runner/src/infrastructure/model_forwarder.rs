use std::{
    io,
    sync::{Arc, Mutex},
    time::Duration,
};

use nessa_deployment_core::{DeploymentId, EgressEndpoint};
use rustls::{
    pki_types::{pem::PemObject, CertificateDer, PrivateKeyDer, ServerName},
    ClientConfig, RootCertStore,
};
use tokio::{
    net::{TcpListener, TcpStream},
    task::JoinSet,
};
use tokio_rustls::TlsConnector;

use crate::{domain::runner::Adoption, infrastructure::marked::Dialer};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Clone)]
struct Target {
    host: String,
    port: u16,
    name: ServerName<'static>,
    config: Arc<ClientConfig>,
}

pub struct ModelForwarder {
    dialer: Dialer,
    target: Mutex<Option<Target>>,
}

fn invalid(what: &str, error: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("{what}: {error}"))
}

pub fn egress_name(subject: &str) -> io::Result<String> {
    DeploymentId::of_sandbox_name(subject)
        .map(|deployment| deployment.egress_name())
        .ok_or_else(|| invalid("workload subject", "not a sandbox workload name"))
}

fn workload_roots(chain_pem: &str) -> io::Result<RootCertStore> {
    let mut roots = RootCertStore::empty();
    for root in CertificateDer::pem_slice_iter(chain_pem.as_bytes()).skip(1) {
        roots
            .add(root.map_err(|error| invalid("workload chain", error))?)
            .map_err(|error| invalid("workload chain", error))?;
    }
    if roots.is_empty() {
        return Err(invalid("workload chain", "no root"));
    }
    Ok(roots)
}

impl ModelForwarder {
    pub fn new(dialer: Dialer) -> Self {
        Self {
            dialer,
            target: Mutex::new(None),
        }
    }

    pub fn configure(&self, adoption: &Adoption) -> io::Result<()> {
        let endpoint = EgressEndpoint::parse(&adoption.proxy)
            .ok_or_else(|| invalid("egress url", "not https://host[:port]"))?;
        let (host, port) = (endpoint.host().to_owned(), endpoint.port());
        let certificate = &adoption.certificate;
        let mut chain = CertificateDer::pem_slice_iter(certificate.cert_pem.as_bytes())
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| invalid("workload certificate", error))?;
        chain.extend(
            CertificateDer::pem_slice_iter(certificate.chain_pem.as_bytes())
                .collect::<Result<Vec<_>, _>>()
                .map_err(|error| invalid("workload chain", error))?,
        );
        if chain.is_empty() {
            return Err(invalid("workload certificate", "no certificate"));
        }
        let key = PrivateKeyDer::from_pem_slice(certificate.key_pem.0.as_bytes())
            .map_err(|error| invalid("workload key", error))?;
        let config =
            ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
                .with_safe_default_protocol_versions()
                .map_err(|error| invalid("protocol versions", error))?
                .with_root_certificates(Arc::new(workload_roots(&certificate.chain_pem)?))
                .with_client_auth_cert(chain, key)
                .map_err(|error| invalid("workload certificate", error))?;
        let name = ServerName::try_from(egress_name(&certificate.subject)?)
            .map_err(|error| invalid("egress name", error))?;
        if let Ok(mut target) = self.target.lock() {
            *target = Some(Target {
                host,
                port,
                name,
                config: Arc::new(config),
            });
        }
        Ok(())
    }

    fn target(&self) -> Option<Target> {
        self.target.lock().ok()?.clone()
    }

    async fn forward(&self, mut client: TcpStream) -> io::Result<()> {
        let target = self
            .target()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotConnected, "not adopted"))?;
        let address = tokio::net::lookup_host((target.host.as_str(), target.port))
            .await?
            .next()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "egress host"))?;
        let upstream = nessa_timer::clock::timeout(CONNECT_TIMEOUT, self.dialer.connect(address))
            .await
            .map_err(|_| io::Error::from(io::ErrorKind::TimedOut))??;
        let mut upstream = TlsConnector::from(target.config)
            .connect(target.name, upstream)
            .await?;
        tokio::io::copy_bidirectional(&mut client, &mut upstream).await?;
        Ok(())
    }
}

pub fn serve(listener: TcpListener, forwarder: Arc<ModelForwarder>, tasks: &mut JoinSet<()>) {
    tasks.spawn(async move {
        let mut connections = JoinSet::new();
        while let Ok((client, _)) = listener.accept().await {
            while connections.try_join_next().is_some() {}
            let forwarder = forwarder.clone();
            connections.spawn(async move {
                if let Err(error) = forwarder.forward(client).await {
                    eprintln!("nessa-sandbox-runner: model forwarder: {error}");
                }
            });
        }
    });
}
