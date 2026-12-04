use async_trait::async_trait;
use nessa_deployment::application::{IdentityUnavailable, WorkloadCredentials, WorkloadIdentity};
use std::path::PathBuf;

pub struct FileIdentity {
    directory: PathBuf,
    peer_name: String,
}

impl FileIdentity {
    pub const CERTIFICATE: &'static str = "cert.pem";
    pub const KEY: &'static str = "key.pem";
    pub const TRUST: &'static str = "ca.pem";

    pub fn new(directory: PathBuf, peer_name: String) -> Self {
        Self {
            directory,
            peer_name,
        }
    }
}

#[async_trait]
impl WorkloadIdentity for FileIdentity {
    async fn credentials(&self) -> Result<WorkloadCredentials, IdentityUnavailable> {
        let read = |name: &'static str| {
            let path = self.directory.join(name);
            async move {
                tokio::fs::read(&path)
                    .await
                    .map_err(|error| IdentityUnavailable(format!("{}: {error}", path.display())))
            }
        };
        Ok(WorkloadCredentials {
            certificate_chain_pem: read(Self::CERTIFICATE).await?,
            private_key_pem: read(Self::KEY).await?,
            trust_roots_pem: read(Self::TRUST).await?,
            peer_name: self.peer_name.clone(),
        })
    }
}
