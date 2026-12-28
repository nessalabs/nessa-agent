use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{fmt::Write, sync::Arc};
use zeroize::Zeroizing;

const KEY_BYTES: usize = 32;
const LONGEST_GATEWAY_NAME: usize = 512;

pub trait DocKeyStore: Send + Sync {
    fn read(&self, item: &str) -> Result<Option<Zeroizing<Vec<u8>>>, DocKeyFailure>;
    fn keep(&self, item: &str, key: &[u8]) -> Result<bool, DocKeyFailure>;
    fn forget(&self, item: &str) -> Result<(), DocKeyFailure>;
}

pub struct NoDocKeys;
impl DocKeyStore for NoDocKeys {
    fn read(&self, _: &str) -> Result<Option<Zeroizing<Vec<u8>>>, DocKeyFailure> {
        Ok(None)
    }
    fn keep(&self, _: &str, _: &[u8]) -> Result<bool, DocKeyFailure> {
        Ok(false)
    }
    fn forget(&self, _: &str) -> Result<(), DocKeyFailure> {
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DocKeyFailure {
    Forbidden,
    Invalid,
    Unavailable,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", tag = "operation", deny_unknown_fields)]
pub enum DocKeyRequest {
    Read {
        gateway: String,
    },
    Keep {
        gateway: String,
        key: Zeroizing<String>,
    },
    Forget {
        gateway: String,
    },
}

pub async fn execute(
    store: Arc<dyn DocKeyStore>,
    request: DocKeyRequest,
) -> Result<serde_json::Value, DocKeyFailure> {
    tokio::task::spawn_blocking(move || answer(&*store, request))
        .await
        .map_err(|_| DocKeyFailure::Unavailable)?
}

fn answer(
    store: &dyn DocKeyStore,
    request: DocKeyRequest,
) -> Result<serde_json::Value, DocKeyFailure> {
    match request {
        DocKeyRequest::Read { gateway } => {
            let key = store.read(&item(&gateway)?)?;
            let whole = key.filter(|key| key.len() == KEY_BYTES);
            Ok(whole.map_or(serde_json::Value::Null, |key| STANDARD.encode(&*key).into()))
        }
        DocKeyRequest::Keep { gateway, key } => {
            let bytes = STANDARD
                .decode(key.as_bytes())
                .map(Zeroizing::new)
                .map_err(|_| DocKeyFailure::Invalid)?;
            if bytes.len() != KEY_BYTES {
                return Err(DocKeyFailure::Invalid);
            }
            store.keep(&item(&gateway)?, &bytes).map(Into::into)
        }
        DocKeyRequest::Forget { gateway } => {
            store.forget(&item(&gateway)?)?;
            Ok(serde_json::Value::Null)
        }
    }
}

fn item(gateway: &str) -> Result<String, DocKeyFailure> {
    if gateway.is_empty() || gateway.len() > LONGEST_GATEWAY_NAME {
        return Err(DocKeyFailure::Invalid);
    }
    let mut item = String::from("live-docs-");
    for byte in Sha256::digest(gateway.as_bytes()) {
        let _ = write!(item, "{byte:02x}");
    }
    Ok(item)
}

#[cfg(test)]
#[path = "../../../tests/doc_keys/requests.rs"]
mod tests;
