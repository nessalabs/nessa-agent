use std::sync::Arc;

use async_trait::async_trait;
use nessa_compute::{
    application::ComputeProvider,
    domain::{ComputeError, Refusal},
    infrastructure::{
        modal::ModalConfig, LambdaAccount, LambdaKeys, LambdaProvider, ModalKeys, ModalProvider,
        ModalToken, Programs,
    },
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::compute::application::{on_entry, AccountMaker, OfferedKey};
use nessa_vault::application::{SecretStore, SecretUnavailable};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ModalEntry {
    id: Zeroizing<String>,
    secret: Zeroizing<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct LambdaEntry {
    api_key: Zeroizing<String>,
    ssh_key_name: String,
    ssh_private_key: Zeroizing<String>,
}

async fn saved<T: DeserializeOwned>(entry: &Arc<dyn SecretStore>) -> Result<T, ComputeError> {
    let read = on_entry(entry, |entry| entry.read()).await;
    let bytes = read.map_err(|problem| {
        ComputeError::Unavailable(match problem {
            SecretUnavailable::Locked => "the vault is locked".to_owned(),
            SecretUnavailable::Unavailable => "the vault could not be read".to_owned(),
        })
    })?;
    let bytes = bytes.ok_or_else(|| {
        ComputeError::Unavailable("the account is not connected any more".to_owned())
    })?;
    serde_json::from_slice(&bytes).map_err(|_| Refusal::KeyRefused.into())
}

fn entry(value: &impl Serialize) -> Result<Zeroizing<Vec<u8>>, ComputeError> {
    serde_json::to_vec(value)
        .map(Zeroizing::new)
        .map_err(|error| ComputeError::Unavailable(error.to_string()))
}

pub struct SavedModal(pub Arc<dyn SecretStore>);

#[async_trait]
impl ModalKeys for SavedModal {
    async fn token(&self) -> Result<ModalToken, ComputeError> {
        let ModalEntry { id, secret } = saved(&self.0).await?;
        Ok(ModalToken { id, secret })
    }
}

pub struct SavedLambda(pub Arc<dyn SecretStore>);

#[async_trait]
impl LambdaKeys for SavedLambda {
    async fn account(&self) -> Result<LambdaAccount, ComputeError> {
        let held: LambdaEntry = saved(&self.0).await?;
        Ok(LambdaAccount {
            api_key: held.api_key,
            ssh_key_name: held.ssh_key_name,
            ssh_private_key: held.ssh_private_key,
        })
    }
}

struct Offered(ModalToken);

#[async_trait]
impl ModalKeys for Offered {
    async fn token(&self) -> Result<ModalToken, ComputeError> {
        Ok(self.0.clone())
    }
}

pub struct ModalMaker {
    pub config: ModalConfig,
    pub programs: Arc<dyn Programs>,
}

#[async_trait]
impl AccountMaker for ModalMaker {
    async fn make(&self, offered: OfferedKey) -> Result<Zeroizing<Vec<u8>>, ComputeError> {
        let id = offered
            .id
            .ok_or_else(|| Refusal::Rejected("Modal's key has an ID too".to_owned()))?;
        let token = ModalToken {
            id,
            secret: offered.key,
        };
        let keys = Arc::new(Offered(token.clone()));
        ModalProvider::new(self.config.clone(), keys, self.programs.clone())
            .list(None)
            .await?;
        entry(&ModalEntry {
            id: token.id,
            secret: token.secret,
        })
    }
}

pub struct LambdaMaker(pub Arc<LambdaProvider>);

#[async_trait]
impl AccountMaker for LambdaMaker {
    async fn make(&self, offered: OfferedKey) -> Result<Zeroizing<Vec<u8>>, ComputeError> {
        if offered.id.is_some() {
            return Err(Refusal::Rejected("Lambda's key has no ID".to_owned()).into());
        }
        let name = format!("nessa-{}", Uuid::new_v4().simple());
        let made = self.0.connect(offered.key, &name).await?;
        entry(&LambdaEntry {
            api_key: made.api_key,
            ssh_key_name: made.ssh_key_name,
            ssh_private_key: made.ssh_private_key,
        })
    }
}
