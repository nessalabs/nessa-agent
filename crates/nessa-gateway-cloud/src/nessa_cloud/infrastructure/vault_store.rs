use std::sync::Arc;

use async_trait::async_trait;
use nessa_account_sign_in::domain::DeviceKeys;
use nessa_cloud_client::{DeviceToken, SystemEntropy};
use nessa_cloud_sealing::{Entropy as _, SealingSecret, SigningSecret};
use nessa_protocol::nessa_cloud::encode_hex;
use nessa_vault::{
    application::Vault,
    domain::{EntryName, Failure as VaultFailure},
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use zeroize::{Zeroize, Zeroizing};

use crate::nessa_cloud::application::{
    CloudAccess, CloudSignInStore, DeviceIdentities, DeviceIdentity, StoreError,
};
use crate::nessa_cloud::domain::{CloudAccount, CloudSignIn, KeptSignIns};

const SIGN_INS: &str = "nessa-cloud.sign-ins";
const DEVICE: &str = "nessa-cloud.device";

pub struct NessaCloudVaultAccess(pub Arc<Vault>);

impl CloudAccess for NessaCloudVaultAccess {
    fn generation(&self) -> Option<u64> {
        self.0.unlocked_generation()
    }
}

fn entry(name: &str) -> EntryName {
    EntryName::new(name).expect("a fixed vault entry name is valid")
}

fn vault_problem(failure: VaultFailure) -> StoreError {
    match failure {
        VaultFailure::Locked => StoreError::Locked,
        _ => StoreError::Unavailable,
    }
}

fn unreadable<Problem>(_: Problem) -> StoreError {
    StoreError::Unavailable
}

fn read<Stored: DeserializeOwned>(
    vault: &Vault,
    generation: u64,
    name: &str,
) -> Result<Option<Stored>, StoreError> {
    let read = vault.read_in(generation, &entry(name));
    let Some(secret) = read.map_err(vault_problem)? else {
        return Ok(None);
    };
    let bytes = secret.into_zeroizing();
    serde_json::from_slice(&bytes).map(Some).map_err(unreadable)
}

fn write(
    vault: &Vault,
    generation: u64,
    name: &str,
    stored: &impl Serialize,
) -> Result<(), StoreError> {
    let bytes = Zeroizing::new(serde_json::to_vec(stored).map_err(unreadable)?);
    let written = vault.write_in(generation, &entry(name), &bytes);
    written.map_err(vault_problem)
}

async fn blocking<Done: Send + 'static>(
    work: impl FnOnce() -> Result<Done, StoreError> + Send + 'static,
) -> Result<Done, StoreError> {
    nessa_telemetry::blocking(work).await.map_err(unreadable)?
}

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StoredSignIns {
    current: Option<StoredSignIn>,
    to_end: Vec<Zeroizing<String>>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StoredSignIn {
    token: Zeroizing<String>,
    name: Option<String>,
    email: Option<String>,
    signed_in_by: String,
}

fn token(text: &Zeroizing<String>) -> Result<DeviceToken, StoreError> {
    DeviceToken::read(text.to_string()).map_err(unreadable)
}

fn text(token: &DeviceToken) -> Zeroizing<String> {
    Zeroizing::new(token.as_str().to_owned())
}

impl TryFrom<StoredSignIns> for KeptSignIns {
    type Error = StoreError;

    fn try_from(stored: StoredSignIns) -> Result<Self, StoreError> {
        let current = stored.current.map(|stored| {
            let token = token(&stored.token)?;
            let account = CloudAccount::of(token.account(), stored.name, stored.email);
            Ok(CloudSignIn {
                token,
                account,
                signed_in_by: stored.signed_in_by,
            })
        });
        let to_end = stored.to_end.iter().map(token);
        Ok(Self::of(
            current.transpose()?,
            to_end.collect::<Result<_, _>>()?,
        ))
    }
}

impl From<&KeptSignIns> for StoredSignIns {
    fn from(kept: &KeptSignIns) -> Self {
        Self {
            current: kept.current().map(|current| StoredSignIn {
                token: text(&current.token),
                name: current.account.name().map(str::to_owned),
                email: current.account.email().map(str::to_owned),
                signed_in_by: current.signed_in_by.clone(),
            }),
            to_end: kept.to_end().iter().map(text).collect(),
        }
    }
}

pub struct VaultSignIns(pub Arc<Vault>);

#[async_trait]
impl CloudSignInStore for VaultSignIns {
    async fn load(&self, generation: u64) -> Result<KeptSignIns, StoreError> {
        let vault = self.0.clone();
        blocking(move || {
            let stored = read::<StoredSignIns>(&vault, generation, SIGN_INS)?;
            stored.unwrap_or_default().try_into()
        })
        .await
    }

    async fn save(&self, generation: u64, kept: &KeptSignIns) -> Result<(), StoreError> {
        let vault = self.0.clone();
        if kept.is_empty() {
            return blocking(move || {
                let deleted = vault.delete_in(generation, &entry(SIGN_INS));
                deleted.map_err(vault_problem)
            })
            .await;
        }
        let stored = StoredSignIns::from(kept);
        blocking(move || write(&vault, generation, SIGN_INS, &stored)).await
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StoredDevice {
    device: String,
    signing: [u8; 32],
    sealing: [u8; 32],
}

impl Drop for StoredDevice {
    fn drop(&mut self) {
        self.signing.zeroize();
        self.sealing.zeroize();
    }
}

impl StoredDevice {
    fn random() -> Result<Self, StoreError> {
        let keys = DeviceKeys::random(&SystemEntropy).map_err(unreadable)?;
        let mut id = [0u8; 16];
        SystemEntropy.fill(&mut id).map_err(unreadable)?;
        Ok(Self {
            device: format!("device_{}", encode_hex(&id)),
            signing: *keys.signing.expose(),
            sealing: *keys.sealing.expose(),
        })
    }

    fn identity(&self) -> DeviceIdentity {
        DeviceIdentity {
            device: self.device.clone(),
            keys: DeviceKeys {
                signing: SigningSecret::from_bytes(Zeroizing::new(self.signing)),
                sealing: SealingSecret::from_bytes(Zeroizing::new(self.sealing)),
            },
        }
    }
}

pub struct VaultDeviceIdentities {
    vault: Arc<Vault>,
    making: Arc<std::sync::Mutex<()>>,
}

impl VaultDeviceIdentities {
    pub fn new(vault: Arc<Vault>) -> Self {
        Self {
            vault,
            making: Arc::default(),
        }
    }
}

#[async_trait]
impl DeviceIdentities for VaultDeviceIdentities {
    async fn own(&self, generation: u64) -> Result<DeviceIdentity, StoreError> {
        let vault = self.vault.clone();
        let making = self.making.clone();
        blocking(move || {
            let _one = making
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(stored) = read::<StoredDevice>(&vault, generation, DEVICE)? {
                return Ok(stored.identity());
            }
            let made = StoredDevice::random()?;
            write(&vault, generation, DEVICE, &made)?;
            Ok(made.identity())
        })
        .await
    }
}
