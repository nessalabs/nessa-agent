use std::sync::Arc;

use async_trait::async_trait;
use nessa_vault::{
    application::Vault,
    domain::{EntryName, Failure as VaultFailure},
};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::nessa_cloud::application::StoreError;
use crate::nessa_cloud::webhooks::application::HooksVaultStore;
use crate::nessa_cloud::webhooks::domain::{
    DeadLetterEntry, DeadLetterReason, HookCreator, HookId, HookLabel, HookProvider, HookRecord,
    HookSigningSecret, HooksStateSnapshot, InboxKeyPair, InboxKeyRing, TurnBudget,
    MAX_CLOUD_DEAD_LETTERS, MAX_CLOUD_HOOKS,
};

use super::hpke_envelope::inbox_keypair_from_secret_bytes;

pub struct VaultCloudWebhooksStore(pub Arc<Vault>);

fn keys_entry() -> EntryName {
    EntryName::new("nessa-cloud.inbox-keys").expect("static vault entry name is valid")
}

fn state_entry() -> EntryName {
    EntryName::new("nessa-cloud.webhooks").expect("static vault entry name is valid")
}

fn map_vault_failure(failure: VaultFailure) -> StoreError {
    match failure {
        VaultFailure::Locked => StoreError::Locked,
        _ => StoreError::Unavailable,
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StoredKeyPair {
    secret_hex: String,
    created_at_seconds: u64,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StoredKeyRing {
    current: StoredKeyPair,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    previous: Option<StoredKeyPair>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StoredCreator {
    organization_id: String,
    principal_id: String,
    credential_id: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StoredHook {
    hook_id: String,
    label: String,
    provider: String,
    conversation_id: String,
    url: String,
    signing_secret_hex: String,
    creator: StoredCreator,
    created_at_seconds: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_delivered_at_seconds: Option<u64>,
    #[serde(default)]
    delivered_count: u64,
    #[serde(default)]
    budget_timestamps: Vec<u64>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StoredDeadLetter {
    id: String,
    hook_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hook_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    provider: Option<String>,
    seq: u64,
    received_at_seconds: u64,
    reason: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StoredHooksState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    owner_user_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    owner_hooks_url: Option<String>,
    #[serde(default)]
    after_seq: u64,
    #[serde(default)]
    hooks: Vec<StoredHook>,
    #[serde(default)]
    dead_letters: Vec<StoredDeadLetter>,
}

fn decode_stored_keypair(stored: StoredKeyPair) -> Result<InboxKeyPair, StoreError> {
    let raw = hex::decode(stored.secret_hex).map_err(|_| StoreError::Unavailable)?;
    let secret: [u8; 32] = raw.try_into().map_err(|_| StoreError::Unavailable)?;
    Ok(inbox_keypair_from_secret_bytes(
        secret,
        stored.created_at_seconds,
    ))
}

fn encode_stored_keypair(pair: &InboxKeyPair) -> StoredKeyPair {
    StoredKeyPair {
        secret_hex: hex::encode(pair.secret_key()),
        created_at_seconds: pair.created_at_seconds(),
    }
}

#[async_trait]
impl HooksVaultStore for VaultCloudWebhooksStore {
    async fn load_keys(&self, generation: u64) -> Result<Option<InboxKeyRing>, StoreError> {
        let vault = self.0.clone();
        tokio::task::spawn_blocking(move || {
            let Some(secret) = vault
                .read_in(generation, &keys_entry())
                .map_err(map_vault_failure)?
            else {
                return Ok(None);
            };
            let bytes = secret.into_zeroizing();
            let stored: StoredKeyRing =
                serde_json::from_slice(&bytes).map_err(|_| StoreError::Unavailable)?;
            let current = decode_stored_keypair(stored.current)?;
            let previous = match stored.previous {
                Some(prev) => Some(decode_stored_keypair(prev)?),
                None => None,
            };
            Ok(Some(InboxKeyRing::new(current, previous)))
        })
        .await
        .map_err(|_| StoreError::Unavailable)?
    }

    async fn save_keys(&self, generation: u64, keys: &InboxKeyRing) -> Result<(), StoreError> {
        let vault = self.0.clone();
        let keys = keys.clone();
        tokio::task::spawn_blocking(move || {
            let payload = StoredKeyRing {
                current: encode_stored_keypair(keys.current()),
                previous: keys.previous().map(encode_stored_keypair),
            };
            let bytes =
                Zeroizing::new(serde_json::to_vec(&payload).map_err(|_| StoreError::Unavailable)?);
            vault
                .write_in(generation, &keys_entry(), &bytes)
                .map_err(map_vault_failure)
        })
        .await
        .map_err(|_| StoreError::Unavailable)?
    }

    async fn load_state(&self, generation: u64) -> Result<HooksStateSnapshot, StoreError> {
        let vault = self.0.clone();
        tokio::task::spawn_blocking(move || {
            let Some(secret) = vault
                .read_in(generation, &state_entry())
                .map_err(map_vault_failure)?
            else {
                return Ok(HooksStateSnapshot::default());
            };
            let bytes = secret.into_zeroizing();
            let stored: StoredHooksState =
                serde_json::from_slice(&bytes).map_err(|_| StoreError::Unavailable)?;
            if stored.hooks.len() > MAX_CLOUD_HOOKS
                || stored.dead_letters.len() > MAX_CLOUD_DEAD_LETTERS
            {
                return Err(StoreError::Unavailable);
            }
            let mut hooks = Vec::with_capacity(stored.hooks.len());
            for item in stored.hooks {
                let hook_id = HookId::new(item.hook_id).map_err(|_| StoreError::Unavailable)?;
                let label = HookLabel::new(item.label).map_err(|_| StoreError::Unavailable)?;
                let provider =
                    HookProvider::parse(&item.provider).map_err(|_| StoreError::Unavailable)?;
                let secret = HookSigningSecret::parse_hex(&item.signing_secret_hex)
                    .map_err(|_| StoreError::Unavailable)?;
                let record = HookRecord::new(
                    hook_id,
                    label,
                    provider,
                    item.conversation_id,
                    item.url,
                    secret,
                    HookCreator {
                        organization_id: item.creator.organization_id,
                        principal_id: item.creator.principal_id,
                        credential_id: item.creator.credential_id,
                    },
                    item.created_at_seconds,
                    item.last_delivered_at_seconds,
                    item.delivered_count,
                    TurnBudget::from_timestamps(item.budget_timestamps),
                )
                .map_err(|_| StoreError::Unavailable)?;
                hooks.push(record);
            }
            let mut dead_letters = Vec::with_capacity(stored.dead_letters.len());
            for item in stored.dead_letters {
                let provider = match item.provider {
                    Some(raw) => {
                        Some(HookProvider::parse(&raw).map_err(|_| StoreError::Unavailable)?)
                    }
                    None => None,
                };
                let reason =
                    DeadLetterReason::parse(&item.reason).map_err(|_| StoreError::Unavailable)?;
                let dl = DeadLetterEntry::new(
                    item.id,
                    item.hook_id,
                    item.hook_label,
                    provider,
                    item.seq,
                    item.received_at_seconds,
                    reason,
                )
                .map_err(|_| StoreError::Unavailable)?;
                dead_letters.push(dl);
            }
            Ok(HooksStateSnapshot {
                owner_user_id: stored.owner_user_id,
                owner_hooks_url: stored.owner_hooks_url,
                after_seq: stored.after_seq,
                hooks,
                dead_letters,
            })
        })
        .await
        .map_err(|_| StoreError::Unavailable)?
    }

    async fn save_state(
        &self,
        generation: u64,
        state: &HooksStateSnapshot,
    ) -> Result<(), StoreError> {
        let vault = self.0.clone();
        let state = state.clone();
        tokio::task::spawn_blocking(move || {
            let hooks = state
                .hooks
                .iter()
                .map(|hook| StoredHook {
                    hook_id: hook.hook_id().as_str().to_owned(),
                    label: hook.label().as_str().to_owned(),
                    provider: hook.provider().as_str().to_owned(),
                    conversation_id: hook.conversation_id().to_owned(),
                    url: hook.url().to_owned(),
                    signing_secret_hex: hook.signing_secret().to_hex().as_str().to_owned(),
                    creator: StoredCreator {
                        organization_id: hook.creator().organization_id.clone(),
                        principal_id: hook.creator().principal_id.clone(),
                        credential_id: hook.creator().credential_id.clone(),
                    },
                    created_at_seconds: hook.created_at_seconds(),
                    last_delivered_at_seconds: hook.last_delivered_at_seconds(),
                    delivered_count: hook.delivered_count(),
                    budget_timestamps: hook.budget().timestamps().to_vec(),
                })
                .collect();
            let dead_letters = state
                .dead_letters
                .iter()
                .map(|dl| StoredDeadLetter {
                    id: dl.id().to_owned(),
                    hook_id: dl.hook_id().to_owned(),
                    hook_label: dl.hook_label().map(str::to_owned),
                    provider: dl.provider().map(|p| p.as_str().to_owned()),
                    seq: dl.seq(),
                    received_at_seconds: dl.received_at_seconds(),
                    reason: dl.reason().as_str().to_owned(),
                })
                .collect();
            let payload = StoredHooksState {
                owner_user_id: state.owner_user_id.clone(),
                owner_hooks_url: state.owner_hooks_url.clone(),
                after_seq: state.after_seq,
                hooks,
                dead_letters,
            };
            let bytes =
                Zeroizing::new(serde_json::to_vec(&payload).map_err(|_| StoreError::Unavailable)?);
            vault
                .write_in(generation, &state_entry(), &bytes)
                .map_err(map_vault_failure)
        })
        .await
        .map_err(|_| StoreError::Unavailable)?
    }
}
