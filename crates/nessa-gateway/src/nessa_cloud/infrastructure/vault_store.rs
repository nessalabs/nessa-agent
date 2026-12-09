use std::sync::Arc;

use async_trait::async_trait;
use nessa_vault::{application::Vault, domain::EntryName};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::nessa_cloud::application::{CloudAccess, CloudConnectionStore, StoreUnavailable};
use crate::nessa_cloud::domain::{
    AdmissionToken, CloudAccount, CloudTier, GatewayPublicKey, VerifiedCloudConnection,
};

pub struct NessaCloudVaultAccess(pub Arc<Vault>);

impl CloudAccess for NessaCloudVaultAccess {
    fn generation(&self) -> Option<u64> {
        self.0.unlocked_generation()
    }
}

pub struct VaultCloudConnectionStore(pub Arc<Vault>);

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StoredConnection {
    user_id: String,
    #[serde(default)]
    username: Option<String>,
    #[serde(default)]
    email: Option<String>,
    tier: String,
    expires_at_seconds: u64,
    gateway_key: String,
    hooks_url: String,
    relay_url: String,
    admission_token: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BorrowedConnection<'a> {
    user_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    username: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    email: Option<&'a str>,
    tier: &'a str,
    expires_at_seconds: u64,
    gateway_key: &'a str,
    hooks_url: &'a str,
    relay_url: &'a str,
    admission_token: &'a str,
}

fn entry_name() -> EntryName {
    EntryName::new("nessa-cloud.account").expect("static vault entry name is valid")
}

#[async_trait]
impl CloudConnectionStore for VaultCloudConnectionStore {
    async fn load(
        &self,
        generation: u64,
    ) -> Result<Option<VerifiedCloudConnection>, StoreUnavailable> {
        let vault = self.0.clone();
        tokio::task::spawn_blocking(move || {
            let Some(secret) = vault
                .read_in(generation, &entry_name())
                .map_err(|_| StoreUnavailable)?
            else {
                return Ok(None);
            };
            let bytes = secret.into_zeroizing();
            let stored: StoredConnection =
                serde_json::from_slice(&bytes).map_err(|_| StoreUnavailable)?;
            let tier = CloudTier::parse(&stored.tier).map_err(|_| StoreUnavailable)?;
            let account = CloudAccount::new(
                stored.user_id,
                stored.username,
                stored.email,
                tier,
                stored.expires_at_seconds,
            )
            .map_err(|_| StoreUnavailable)?;
            let gateway_key =
                GatewayPublicKey::parse_hex(&stored.gateway_key).map_err(|_| StoreUnavailable)?;
            let token =
                AdmissionToken::new(stored.admission_token).map_err(|_| StoreUnavailable)?;
            let connection = VerifiedCloudConnection::new(
                account,
                gateway_key,
                stored.hooks_url,
                stored.relay_url,
                token,
            )
            .map_err(|_| StoreUnavailable)?;
            Ok(Some(connection))
        })
        .await
        .map_err(|_| StoreUnavailable)?
    }

    async fn save(
        &self,
        generation: u64,
        connection: &VerifiedCloudConnection,
    ) -> Result<(), StoreUnavailable> {
        let vault = self.0.clone();
        let connection = connection.clone();
        tokio::task::spawn_blocking(move || {
            let gateway_hex = connection.gateway_key().to_hex();
            let account = connection.account();
            let bytes = Zeroizing::new(
                serde_json::to_vec(&BorrowedConnection {
                    user_id: account.user_id(),
                    username: account.username(),
                    email: account.email(),
                    tier: account.tier().as_str(),
                    expires_at_seconds: account.expires_at_seconds(),
                    gateway_key: &gateway_hex,
                    hooks_url: connection.hooks_url(),
                    relay_url: connection.relay_url(),
                    admission_token: connection.admission_token().as_str(),
                })
                .map_err(|_| StoreUnavailable)?,
            );
            vault
                .write_in(generation, &entry_name(), &bytes)
                .map_err(|_| StoreUnavailable)
        })
        .await
        .map_err(|_| StoreUnavailable)?
    }

    async fn delete(&self, generation: u64) -> Result<(), StoreUnavailable> {
        let vault = self.0.clone();
        tokio::task::spawn_blocking(move || {
            vault
                .delete_in(generation, &entry_name())
                .map_err(|_| StoreUnavailable)
        })
        .await
        .map_err(|_| StoreUnavailable)?
    }
}
