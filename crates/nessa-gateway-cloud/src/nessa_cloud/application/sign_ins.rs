use std::sync::Arc;

use async_trait::async_trait;
use nessa_account_sign_in::application::{Session, SignIn, SignIns, SignedIn, StoreProblem};
use nessa_cloud_client::DeviceToken;
use nessa_telemetry::Run;

use super::{CloudAccess, CloudConnectionWatcher, CloudError, NessaCloudConnections};

pub struct CloudSignIns {
    pub access: Arc<dyn CloudAccess>,
    pub connections: Arc<NessaCloudConnections>,
}

#[async_trait]
impl SignIns for CloudSignIns {
    fn generation(&self) -> Option<u64> {
        self.access.generation()
    }

    async fn read(&self) -> Result<Option<(u64, SignIn)>, StoreProblem> {
        let found = self.connections.current_sign_in().await;
        Ok(found.map_err(problem)?.map(|(generation, current, keys)| {
            let sign_in = SignIn {
                session: Session {
                    account: current.token.account().to_owned(),
                    device: current.token.device().to_owned(),
                },
                person: current.signed_in_by,
                token: current.token,
                keys,
            };
            (generation, sign_in)
        }))
    }

    async fn keeps(&self, generation: u64, renewed: &DeviceToken) -> Result<(), StoreProblem> {
        let kept = self.connections.keeps(generation, renewed).await;
        kept.map_err(problem)
    }

    fn refused(&self, generation: u64, token: &DeviceToken) {
        let connections = self.connections.clone();
        let sign_in = token.sign_in().to_owned();
        tokio::spawn(Run::here().carry(async move {
            connections.is_refused(generation, &sign_in).await;
        }));
    }
}

fn problem(problem: CloudError) -> StoreProblem {
    match problem {
        CloudError::VaultLocked => StoreProblem::Locked,
        CloudError::StorageUnavailable
        | CloudError::AuditUnavailable
        | CloudError::CallbackUnavailable => StoreProblem::Unavailable,
    }
}

#[async_trait]
impl CloudConnectionWatcher for SignedIn {
    async fn connection_ends(&self) {
        self.ends().await;
    }

    fn connection_changed(&self) {
        self.changes();
    }
}
