use std::sync::Arc;

use async_trait::async_trait;
use nessa_account_key::application::{Clock, Session, SignIn, SignIns, SignedIn, StoreProblem};
use zeroize::Zeroizing;

use crate::nessa_cloud::application::{
    CloudAccess, CloudConnectionWatcher, CloudError, NessaCloudConnections,
};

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
        let found = self.connections.account_access().await;
        let found = found.map_err(|problem| match problem {
            CloudError::VaultLocked => StoreProblem::Locked,
            CloudError::StorageUnavailable
            | CloudError::AuditUnavailable
            | CloudError::CallbackUnavailable => StoreProblem::Unavailable,
        })?;
        Ok(found.map(|(generation, access)| {
            let sign_in = SignIn {
                session: Session {
                    account: access.account,
                    device: access.device,
                },
                person: access.person,
                token: Zeroizing::new(access.token.as_str().to_owned()),
            };
            (generation, sign_in)
        }))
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

pub struct KeyClock(pub Arc<dyn nessa_auth::application::ports::Clock>);

impl Clock for KeyClock {
    fn now_ms(&self) -> u64 {
        self.0.unix_milliseconds()
    }
}
