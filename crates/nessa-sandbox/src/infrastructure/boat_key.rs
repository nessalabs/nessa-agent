use std::{fmt, sync::Arc};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use super::{
    boat::BoatKeys,
    labels::hex,
    secret_workload::{ImportedBy, Unrecorded},
};
use crate::{
    application::{SandboxError, SandboxSecrets, SecretError, SecretValue},
    domain::SecretRef,
};

pub const BOAT_API_KEY: &str = "boat-api-key";
const MAX_KEY_BYTES: usize = 512;

pub fn boat_api_key() -> SecretRef {
    SecretRef {
        scope: "deployment".to_owned(),
        name: BOAT_API_KEY.to_owned(),
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct KeyRow {
    key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    unrecorded: Option<Unrecorded>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SetKey {
    pub fingerprint: String,
    pub replaced: Option<String>,
    pub by: ImportedBy,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StoredKey {
    Absent,
    Recorded,
    Unrecorded(SetKey),
    Unreadable(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum KeyError {
    Invalid,
    Unrecorded(String),
    Store(String),
}

impl fmt::Display for KeyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid => write!(
                formatter,
                "the file must hold one Boat API key: printable text with no spaces, at most {MAX_KEY_BYTES} bytes"
            ),
            Self::Unrecorded(fingerprint) => write!(
                formatter,
                "the stored Boat API key {fingerprint} has no audit record yet, and a key is not replaced before its setting is recorded"
            ),
            Self::Store(detail) => write!(formatter, "the Boat API key was not stored: {detail}"),
        }
    }
}

fn stored(error: SecretError) -> KeyError {
    KeyError::Store(error.to_string())
}

pub fn key_fingerprint(key: &str) -> String {
    format!("sha256:{}", &hex(&Sha256::digest(key.as_bytes()))[..16])
}

fn valid(key: &str) -> Option<&str> {
    let key = key.trim();
    (!key.is_empty()
        && key.len() <= MAX_KEY_BYTES
        && key.bytes().all(|byte| byte.is_ascii_graphic()))
    .then_some(key)
}

enum Held {
    Absent,
    Key(KeyRow),
    Unreadable(String),
}

fn held(secrets: &dyn SandboxSecrets) -> Result<Held, KeyError> {
    let Some(row) = secrets.read(&boat_api_key()).map_err(stored)? else {
        return Ok(Held::Absent);
    };
    Ok(match serde_json::from_slice::<KeyRow>(&row) {
        Ok(row) => Held::Key(row),
        Err(error) => Held::Unreadable(format!(
            "the stored row is not a Boat API key ({:?} at line {} column {})",
            error.classify(),
            error.line(),
            error.column()
        )),
    })
}

fn keep(secrets: &dyn SandboxSecrets, row: KeyRow) -> Result<(), KeyError> {
    let written = serde_json::to_vec(&row)
        .map(Zeroizing::new)
        .map_err(|error| KeyError::Store(error.to_string()));
    drop(Zeroizing::new(row.key));
    secrets.write(&boat_api_key(), &written?).map_err(stored)
}

pub fn stored_boat_key(secrets: &dyn SandboxSecrets) -> Result<StoredKey, KeyError> {
    let row = match held(secrets)? {
        Held::Absent => return Ok(StoredKey::Absent),
        Held::Unreadable(why) => return Ok(StoredKey::Unreadable(why)),
        Held::Key(row) => row,
    };
    let fingerprint = key_fingerprint(&row.key);
    drop(Zeroizing::new(row.key));
    Ok(match row.unrecorded {
        None => StoredKey::Recorded,
        Some(unrecorded) => StoredKey::Unrecorded(SetKey {
            fingerprint,
            replaced: unrecorded.replaced,
            by: ImportedBy {
                initiator: unrecorded.initiator,
                epoch: unrecorded.epoch,
            },
        }),
    })
}

pub fn boat_key_recorded(secrets: &dyn SandboxSecrets, fingerprint: &str) -> Result<(), KeyError> {
    let Held::Key(mut row) = held(secrets)? else {
        return Ok(());
    };
    if row.unrecorded.is_none() || key_fingerprint(&row.key) != fingerprint {
        drop(Zeroizing::new(row.key));
        return Ok(());
    }
    row.unrecorded = None;
    keep(secrets, row)
}

pub fn set_boat_key(
    secrets: &dyn SandboxSecrets,
    key: &str,
    by: &ImportedBy,
) -> Result<SetKey, KeyError> {
    let key = valid(key).ok_or(KeyError::Invalid)?;
    let replaced = match held(secrets)? {
        Held::Absent | Held::Unreadable(_) => None,
        Held::Key(row) => {
            let replaced = key_fingerprint(&row.key);
            drop(Zeroizing::new(row.key));
            if row.unrecorded.is_some() {
                return Err(KeyError::Unrecorded(replaced));
            }
            Some(replaced)
        }
    };
    let fingerprint = key_fingerprint(key);
    keep(
        secrets,
        KeyRow {
            key: key.to_owned(),
            unrecorded: Some(Unrecorded {
                initiator: by.initiator.clone(),
                epoch: by.epoch,
                replaced: replaced.clone(),
            }),
        },
    )?;
    Ok(SetKey {
        fingerprint,
        replaced,
        by: by.clone(),
    })
}

pub struct StoredBoatKey(pub Arc<dyn SandboxSecrets>);

#[async_trait]
impl BoatKeys for StoredBoatKey {
    async fn key(&self) -> Result<Option<SecretValue>, SandboxError> {
        let unavailable = |why: String| SandboxError::Unavailable(why);
        match held(self.0.as_ref()).map_err(|error| unavailable(error.to_string()))? {
            Held::Absent => Ok(None),
            Held::Unreadable(why) => Err(unavailable(why)),
            Held::Key(row) if row.unrecorded.is_some() => {
                drop(Zeroizing::new(row.key));
                Err(unavailable(
                    "the Boat API key was set but its audit record is not written yet; run nessa deployment set-boat-key again to write it".to_owned(),
                ))
            }
            Held::Key(row) => {
                let value = SecretValue::new(row.key.as_str());
                drop(Zeroizing::new(row.key));
                Ok(Some(value))
            }
        }
    }
}
