use std::sync::Arc;

use async_trait::async_trait;
use nessa_protocol::nessa_cloud::{decode_hex_32, encode_hex};
use nessa_vault::{
    application::Vault,
    domain::{EntryName, Failure as VaultFailure},
};
use serde::{Deserialize, Serialize};

use crate::nessa_cloud::application::StoreError;
use crate::nessa_cloud::directory::application::DirectoryStore;
use crate::nessa_cloud::directory::domain::DirectoryRecord;

pub struct VaultDirectoryStore(pub Arc<Vault>);

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StoredListing {
    seq: u64,
    digest: String,
    listed_at_ms: u64,
}

fn entry_name() -> EntryName {
    EntryName::new("nessa-cloud.directory").expect("static vault entry name is valid")
}

fn map_vault_failure(failure: VaultFailure) -> StoreError {
    match failure {
        VaultFailure::Locked => StoreError::Locked,
        _ => StoreError::Unavailable,
    }
}

#[async_trait]
impl DirectoryStore for VaultDirectoryStore {
    async fn load(&self, generation: u64) -> Result<Option<DirectoryRecord>, StoreError> {
        let vault = self.0.clone();
        tokio::task::spawn_blocking(move || {
            let Some(secret) = vault
                .read_in(generation, &entry_name())
                .map_err(map_vault_failure)?
            else {
                return Ok(None);
            };
            let stored: StoredListing = serde_json::from_slice(&secret.into_zeroizing())
                .map_err(|_| StoreError::Unavailable)?;
            Ok(Some(DirectoryRecord {
                seq: stored.seq,
                digest: decode_hex_32(&stored.digest).ok_or(StoreError::Unavailable)?,
                listed_at_ms: stored.listed_at_ms,
            }))
        })
        .await
        .map_err(|_| StoreError::Unavailable)?
    }

    async fn save(&self, generation: u64, record: &DirectoryRecord) -> Result<(), StoreError> {
        let vault = self.0.clone();
        let bytes = serde_json::to_vec(&StoredListing {
            seq: record.seq,
            digest: encode_hex(&record.digest),
            listed_at_ms: record.listed_at_ms,
        })
        .map_err(|_| StoreError::Unavailable)?;
        tokio::task::spawn_blocking(move || {
            vault
                .write_in(generation, &entry_name(), &bytes)
                .map_err(map_vault_failure)
        })
        .await
        .map_err(|_| StoreError::Unavailable)?
    }

    async fn delete(&self, generation: u64) -> Result<(), StoreError> {
        let vault = self.0.clone();
        tokio::task::spawn_blocking(move || {
            vault
                .delete_in(generation, &entry_name())
                .map_err(map_vault_failure)
        })
        .await
        .map_err(|_| StoreError::Unavailable)?
    }
}
