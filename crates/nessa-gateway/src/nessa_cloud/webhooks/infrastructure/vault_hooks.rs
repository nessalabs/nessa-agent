use std::sync::Arc;

use async_trait::async_trait;
use nessa_vault::{
    application::Vault,
    domain::{EntryName, Failure as VaultFailure},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::nessa_cloud::application::StoreError;
use crate::nessa_cloud::webhooks::application::HooksVaultStore;
use crate::nessa_cloud::webhooks::domain::{
    ChosenChat, DeadLetterEntry, DeadLetterHook, DeadLetterReason, HookCreator, HookId, HookLabel,
    HookProblem, HookProvider, HookRecord, HookSigningSecret, HooksState, InboxOwner, Place,
    TurnBudget, UnfinishedHook, MAX_CLOUD_DEAD_LETTERS, MAX_CLOUD_HOOKS, MAX_UNFINISHED_CHANGES,
};

pub struct VaultCloudWebhooksStore(pub Arc<Vault>);

fn entry_of(owner: &InboxOwner) -> Result<EntryName, StoreError> {
    let account = hex::encode(Sha256::digest(owner.account.as_bytes()));
    EntryName::new(format!("nessa-cloud.webhook-inbox.{}", &account[..32]))
        .map_err(|_| StoreError::Unavailable)
}

fn map_vault_failure(failure: VaultFailure) -> StoreError {
    match failure {
        VaultFailure::Locked => StoreError::Locked,
        _ => StoreError::Unavailable,
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StoredOwner {
    account: String,
    device: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StoredPlace {
    inbox: String,
    after: u64,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StoredChosen {
    order: u64,
    conversation_id: String,
    since_seconds: u64,
    tried_seconds: u64,
    last_tried_seconds: u64,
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
    signing_secret: Option<Zeroizing<String>>,
    creator: StoredCreator,
    created_at_seconds: u64,
    last_delivered_at_seconds: Option<u64>,
    delivered_count: u64,
    budget_timestamps: Vec<u64>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StoredDeadLetterHook {
    hook_id: String,
    label: Option<String>,
    provider: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StoredDeadLetter {
    id: String,
    hook: Option<StoredDeadLetterHook>,
    conversation_id: Option<String>,
    count: u64,
    at_seconds: u64,
    reason: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StoredUnfinished {
    request: String,
    name: String,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StoredState {
    owner: Option<StoredOwner>,
    place: Option<StoredPlace>,
    chosen: Option<StoredChosen>,
    hooks: Vec<StoredHook>,
    dead_letters: Vec<StoredDeadLetter>,
    unfinished: Vec<StoredUnfinished>,
    leaving: Vec<String>,
}

impl TryFrom<StoredHook> for HookRecord {
    type Error = HookProblem;

    fn try_from(stored: StoredHook) -> Result<Self, HookProblem> {
        HookRecord::new(
            HookId::new(stored.hook_id)?,
            HookLabel::new(stored.label)?,
            HookProvider::parse(&stored.provider)?,
            stored.conversation_id,
            stored.url,
            stored
                .signing_secret
                .map(|secret| HookSigningSecret::new(secret.as_str().to_owned()))
                .transpose()?,
            HookCreator {
                organization_id: stored.creator.organization_id,
                principal_id: stored.creator.principal_id,
                credential_id: stored.creator.credential_id,
            },
            stored.created_at_seconds,
            stored.last_delivered_at_seconds,
            stored.delivered_count,
            TurnBudget::from_timestamps(stored.budget_timestamps),
        )
    }
}

impl From<&HookRecord> for StoredHook {
    fn from(hook: &HookRecord) -> Self {
        Self {
            hook_id: hook.hook_id().as_str().to_owned(),
            label: hook.label().as_str().to_owned(),
            provider: hook.provider().as_str().to_owned(),
            conversation_id: hook.conversation_id().to_owned(),
            url: hook.url().to_owned(),
            signing_secret: hook
                .signing_secret()
                .map(|secret| Zeroizing::new(secret.as_str().to_owned())),
            creator: StoredCreator {
                organization_id: hook.creator().organization_id.clone(),
                principal_id: hook.creator().principal_id.clone(),
                credential_id: hook.creator().credential_id.clone(),
            },
            created_at_seconds: hook.created_at_seconds(),
            last_delivered_at_seconds: hook.last_delivered_at_seconds(),
            delivered_count: hook.delivered_count(),
            budget_timestamps: hook.budget().timestamps().to_vec(),
        }
    }
}

impl TryFrom<StoredDeadLetter> for DeadLetterEntry {
    type Error = HookProblem;

    fn try_from(stored: StoredDeadLetter) -> Result<Self, HookProblem> {
        let hook = stored.hook.map(|hook| {
            Ok::<_, HookProblem>(DeadLetterHook {
                hook_id: HookId::new(hook.hook_id)?,
                label: hook.label.map(HookLabel::new).transpose()?,
                provider: hook
                    .provider
                    .as_deref()
                    .map(HookProvider::parse)
                    .transpose()?,
            })
        });
        DeadLetterEntry::new(
            stored.id,
            hook.transpose()?,
            stored.conversation_id,
            stored.count,
            stored.at_seconds,
            DeadLetterReason::parse(&stored.reason)?,
        )
    }
}

impl From<&DeadLetterEntry> for StoredDeadLetter {
    fn from(entry: &DeadLetterEntry) -> Self {
        Self {
            id: entry.id().to_owned(),
            hook: entry.hook().map(|hook| StoredDeadLetterHook {
                hook_id: hook.hook_id.as_str().to_owned(),
                label: hook.label.as_ref().map(|label| label.as_str().to_owned()),
                provider: hook.provider.map(|one| one.as_str().to_owned()),
            }),
            conversation_id: entry.conversation_id().map(str::to_owned),
            count: entry.count(),
            at_seconds: entry.at_seconds(),
            reason: entry.reason().as_str().to_owned(),
        }
    }
}

impl TryFrom<StoredState> for HooksState {
    type Error = HookProblem;

    fn try_from(stored: StoredState) -> Result<Self, HookProblem> {
        let is_too_much = stored.hooks.len() > MAX_CLOUD_HOOKS
            || stored.dead_letters.len() > MAX_CLOUD_DEAD_LETTERS
            || stored.unfinished.len() + stored.leaving.len() > MAX_UNFINISHED_CHANGES;
        if is_too_much {
            return Err(HookProblem::LimitReached);
        }
        Ok(Self {
            owner: stored.owner.map(|owner| InboxOwner {
                account: owner.account,
                device: owner.device,
            }),
            place: stored
                .place
                .map(|place| Place::new(place.inbox, place.after))
                .unwrap_or_default(),
            chosen: stored.chosen.map(|chosen| ChosenChat {
                order: chosen.order,
                conversation_id: chosen.conversation_id,
                since_seconds: chosen.since_seconds,
                tried_seconds: chosen.tried_seconds,
                last_tried_seconds: chosen.last_tried_seconds,
            }),
            hooks: collected(stored.hooks)?,
            dead_letters: collected(stored.dead_letters)?,
            unfinished: stored
                .unfinished
                .into_iter()
                .map(|one| UnfinishedHook {
                    request: one.request,
                    name: one.name,
                })
                .collect(),
            leaving: stored
                .leaving
                .into_iter()
                .map(HookId::new)
                .collect::<Result<_, _>>()?,
        })
    }
}

impl From<&HooksState> for StoredState {
    fn from(state: &HooksState) -> Self {
        Self {
            owner: state.owner.as_ref().map(|owner| StoredOwner {
                account: owner.account.clone(),
                device: owner.device.clone(),
            }),
            place: state.place.inbox().map(|inbox| StoredPlace {
                inbox: inbox.to_owned(),
                after: state.place.after(),
            }),
            chosen: state.chosen.as_ref().map(|chosen| StoredChosen {
                order: chosen.order,
                conversation_id: chosen.conversation_id.clone(),
                since_seconds: chosen.since_seconds,
                tried_seconds: chosen.tried_seconds,
                last_tried_seconds: chosen.last_tried_seconds,
            }),
            hooks: state.hooks.iter().map(StoredHook::from).collect(),
            dead_letters: state.dead_letters.iter().map(Into::into).collect(),
            unfinished: state
                .unfinished
                .iter()
                .map(|one| StoredUnfinished {
                    request: one.request.clone(),
                    name: one.name.clone(),
                })
                .collect(),
            leaving: state
                .leaving
                .iter()
                .map(|hook_id| hook_id.as_str().to_owned())
                .collect(),
        }
    }
}

fn collected<From, To: TryFrom<From, Error = HookProblem>>(
    stored: Vec<From>,
) -> Result<Vec<To>, HookProblem> {
    stored.into_iter().map(To::try_from).collect()
}

#[async_trait]
impl HooksVaultStore for VaultCloudWebhooksStore {
    async fn load(&self, generation: u64, owner: &InboxOwner) -> Result<HooksState, StoreError> {
        let vault = self.0.clone();
        let entry = entry_of(owner)?;
        let owner = owner.clone();
        nessa_telemetry::blocking(move || {
            let read = vault.read_in(generation, &entry);
            let Some(secret) = read.map_err(map_vault_failure)? else {
                return Ok(HooksState::default().of(&owner));
            };
            let stored: StoredState = serde_json::from_slice(&secret.into_zeroizing())
                .map_err(|_| StoreError::Unavailable)?;
            let state: HooksState = stored.try_into().map_err(|_| StoreError::Unavailable)?;
            Ok(state.of(&owner))
        })
        .await
        .map_err(|_| StoreError::Unavailable)?
    }

    async fn save(&self, generation: u64, state: &HooksState) -> Result<(), StoreError> {
        let vault = self.0.clone();
        let entry = entry_of(state.owner.as_ref().ok_or(StoreError::Unavailable)?)?;
        let stored = StoredState::from(state);
        nessa_telemetry::blocking(move || {
            let bytes = serde_json::to_vec(&stored).map_err(|_| StoreError::Unavailable)?;
            vault
                .write_in(generation, &entry, &Zeroizing::new(bytes))
                .map_err(map_vault_failure)
        })
        .await
        .map_err(|_| StoreError::Unavailable)?
    }
}
