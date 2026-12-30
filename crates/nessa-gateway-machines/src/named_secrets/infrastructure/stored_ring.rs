use std::sync::Arc;

use nessa_vault::application::{SecretStore, SecretUnavailable};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::named_secrets::application::{RingStore, SecretError};
use crate::named_secrets::domain::{NamedSecret, Ring, SecretName, SecretValue, ServiceName};

#[derive(Serialize)]
struct Written<'a> {
    owner: &'a str,
    name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    service: Option<&'a str>,
    value: &'a str,
    chats: &'a [String],
    #[serde(skip_serializing_if = "Option::is_none")]
    ends_at_ms: Option<u64>,
}

#[derive(Deserialize)]
struct Read {
    owner: String,
    name: String,
    #[serde(default)]
    service: Option<String>,
    value: Zeroizing<String>,
    chats: Vec<String>,
    #[serde(default)]
    ends_at_ms: Option<u64>,
}

impl Read {
    fn checked(self) -> Option<NamedSecret> {
        let service = match self.service {
            Some(service) => Some(ServiceName::new(service)?),
            None => None,
        };
        Some(NamedSecret {
            owner: self.owner,
            name: SecretName::new(self.name)?,
            service,
            value: SecretValue::new(self.value)?,
            chats: self.chats,
            ends_at_ms: self.ends_at_ms,
        })
    }
}

pub struct StoredRing(Arc<dyn SecretStore>);

impl StoredRing {
    pub fn new(entry: Arc<dyn SecretStore>) -> Self {
        Self(entry)
    }
}

fn why(problem: SecretUnavailable) -> SecretError {
    match problem {
        SecretUnavailable::Locked => SecretError::VaultLocked,
        SecretUnavailable::Unavailable => SecretError::StorageUnavailable,
    }
}

impl RingStore for StoredRing {
    fn read(&self) -> Result<Ring, SecretError> {
        let bytes = match self.0.read() {
            Err(SecretUnavailable::Locked) if !self.0.was_ever_set_up() => None,
            read => read.map_err(why)?,
        };
        let Some(bytes) = bytes else {
            return Ok(Ring::default());
        };
        let read: Vec<Read> =
            serde_json::from_slice(&bytes).map_err(|_| SecretError::Unreadable)?;
        let kept: Option<Vec<_>> = read.into_iter().map(Read::checked).collect();
        kept.map(Ring::from).ok_or(SecretError::Unreadable)
    }

    fn write(&self, ring: &Ring) -> Result<(), SecretError> {
        let written: Vec<_> = ring
            .iter()
            .map(|one| Written {
                owner: &one.owner,
                name: one.name.as_str(),
                service: one.service.as_ref().map(ServiceName::as_str),
                value: one.value.expose(),
                chats: &one.chats,
                ends_at_ms: one.ends_at_ms,
            })
            .collect();
        let bytes = serde_json::to_vec(&written).map(Zeroizing::new);
        let bytes = bytes.map_err(|_| SecretError::StorageUnavailable)?;
        if bytes.len() > nessa_vault::contract::MAXIMUM_ENTRY_BYTES {
            return Err(SecretError::LimitReached);
        }
        self.0.write(&bytes).map_err(why)
    }
}
