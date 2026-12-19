use super::super::application::{LinkStateStore, PersistedLinkState};
use base64::Engine as _;
use nessa_auth::domain::pairing::DeviceKey;
use nessa_auth::domain::OrganizationId;
use nessa_enterprise::application::Answer;
use nessa_enterprise::domain::{Digest, EnterpriseId, PinnedKeys};
use nessa_enterprise::infrastructure::wire::{decode_response, encode_response, Response};
use nessa_sql::{params, SqlSchema, SqlStore};
use serde::{Deserialize, Serialize};

pub const SCHEMA: SqlSchema = SqlSchema {
    name: "enterpriselink",
    sqlite: "PRAGMA user_version = 1;
CREATE TABLE enterprise_link(
    singleton INTEGER PRIMARY KEY CHECK(singleton = 1),
    body BLOB NOT NULL);",
    postgres: "CREATE TABLE enterprise_link(
    singleton bigint PRIMARY KEY CHECK(singleton = 1),
    body bytea NOT NULL);",
};

#[derive(Clone)]
pub struct SqlLinkStore {
    store: SqlStore,
}

impl SqlLinkStore {
    pub fn new(store: SqlStore) -> Self {
        Self { store }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredLinkState {
    enterprise: String,
    organization: String,
    keys: Vec<String>,
    dropped: Vec<String>,
    tls_root: Option<String>,
    #[serde(default)]
    authority_origin: Option<String>,
    last_view: Option<String>,
}

fn encode_b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

fn decode_32(raw: &str, label: &str) -> Result<[u8; 32], String> {
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(raw)
        .map_err(|error| format!("enterprise link {label}: {error}"))?;
    bytes
        .try_into()
        .map_err(|_| format!("enterprise link {label}: expected 32 bytes"))
}

impl LinkStateStore for SqlLinkStore {
    fn load(&self) -> Result<Option<PersistedLinkState>, String> {
        let body: Option<Vec<u8>> = self
            .store
            .read(|tx| {
                let row =
                    tx.query_opt("SELECT body FROM enterprise_link WHERE singleton = 1", &[])?;
                row.map(|row| row.get::<Vec<u8>>(0)).transpose()
            })
            .map_err(|error| format!("enterprise link read: {error}"))?;
        let Some(body) = body else {
            return Ok(None);
        };
        let stored: StoredLinkState = serde_json::from_slice(&body)
            .map_err(|error| format!("enterprise link decode: {error}"))?;
        let enterprise = EnterpriseId::new(stored.enterprise)
            .map_err(|error| format!("enterprise link enterprise: {error}"))?;
        let organization = OrganizationId::new(stored.organization)
            .map_err(|error| format!("enterprise link organization: {error}"))?;
        if stored.keys.is_empty() {
            return Err("enterprise link keys: empty".into());
        }
        let mut keys = Vec::with_capacity(stored.keys.len());
        for raw in &stored.keys {
            keys.push(DeviceKey::new(decode_32(raw, "key")?));
        }
        let mut dropped = Vec::with_capacity(stored.dropped.len());
        for raw in &stored.dropped {
            dropped.push(DeviceKey::new(decode_32(raw, "dropped")?));
        }
        let tls_root: Option<Digest> = stored
            .tls_root
            .as_deref()
            .map(|raw| decode_32(raw, "tls_root"))
            .transpose()?;
        let last_view = match stored.last_view {
            Some(raw) => {
                let response = decode_response(&raw)
                    .map_err(|error| format!("enterprise link view: {error:?}"))?;
                match response.answer {
                    Answer::View(signed) => Some(signed),
                    _ => return Err("enterprise link view: unexpected response variant".into()),
                }
            }
            None => None,
        };
        Ok(Some(PersistedLinkState {
            pinned: PinnedKeys::restored(enterprise, organization, keys, dropped),
            tls_root,
            authority_origin: stored.authority_origin,
            last_view,
        }))
    }

    fn save(&self, state: &PersistedLinkState) -> Result<(), String> {
        let last_view = match &state.last_view {
            Some(signed) => {
                let response = Response {
                    id: "link".to_owned(),
                    answer: Answer::View(signed.clone()),
                };
                let value = encode_response(&response)
                    .map_err(|error| format!("enterprise link view encode: {error:?}"))?;
                Some(
                    serde_json::to_string(&value)
                        .map_err(|error| format!("enterprise link view json: {error}"))?,
                )
            }
            None => None,
        };
        let stored = StoredLinkState {
            enterprise: state.pinned.enterprise().as_str().to_owned(),
            organization: state.pinned.organization().as_str().to_owned(),
            keys: state
                .pinned
                .keys()
                .map(|key| encode_b64(key.bytes()))
                .collect(),
            dropped: state
                .pinned
                .dropped()
                .map(|key| encode_b64(key.bytes()))
                .collect(),
            tls_root: state.tls_root.as_ref().map(|root| encode_b64(root)),
            authority_origin: state.authority_origin.clone(),
            last_view,
        };
        let bytes = serde_json::to_vec(&stored)
            .map_err(|error| format!("enterprise link encode: {error}"))?;
        self.store
            .write(|tx| {
                tx.execute(
                    "INSERT INTO enterprise_link(singleton, body) VALUES(1, ?1) \
                     ON CONFLICT(singleton) DO UPDATE SET body = excluded.body",
                    params![bytes],
                )?;
                Ok(())
            })
            .map_err(|error: nessa_sql::SqlError| format!("enterprise link write: {error}"))
    }
}
