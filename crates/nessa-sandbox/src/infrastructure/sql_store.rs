use nessa_deployment::{
    application::{Applied, Revision},
    Epoch, Fenced, StoreIncarnation,
};
use nessa_sql::{params, SqlError, SqlSchema, SqlStore, Tx};
use serde::{Deserialize, Serialize};

use crate::{
    application::{
        ProviderKind, SandboxRecord, SandboxState, SandboxStore, SandboxStoreError, Stored,
    },
    domain::{Generation, InstanceNonce, SandboxId, SnapshotRef},
};

pub const SCHEMA: SqlSchema = SqlSchema {
    name: "sandboxes",
    sqlite: "PRAGMA user_version = 1;
CREATE TABLE sandbox_revision(
    singleton INTEGER PRIMARY KEY CHECK(singleton = 1),
    last INTEGER NOT NULL CHECK(last >= 0));
INSERT INTO sandbox_revision(singleton, last) VALUES(1, 0);
CREATE TABLE sandbox_records(
    sandbox TEXT PRIMARY KEY,
    revision INTEGER NOT NULL CHECK(revision > 0),
    body BLOB NOT NULL);",
    postgres: "CREATE TABLE sandbox_revision(
    singleton bigint PRIMARY KEY CHECK(singleton = 1),
    last bigint NOT NULL CHECK(last >= 0));
INSERT INTO sandbox_revision(singleton, last) VALUES(1, 0);
CREATE TABLE sandbox_records(
    sandbox text PRIMARY KEY,
    revision bigint NOT NULL CHECK(revision > 0),
    body bytea NOT NULL);",
};

#[derive(Clone)]
pub struct SqlSandboxStore {
    store: SqlStore,
}

impl SqlSandboxStore {
    pub fn new(store: SqlStore) -> Self {
        Self { store }
    }
}

fn unavailable(error: SqlError) -> SandboxStoreError {
    SandboxStoreError::Unavailable(error.to_string())
}

enum Outcome {
    Deposed,
    Failed(SqlError),
}

impl From<SqlError> for Outcome {
    fn from(error: SqlError) -> Self {
        match error {
            SqlError::Deposed => Self::Deposed,
            other => Self::Failed(other),
        }
    }
}

fn settle(outcome: Result<Applied, Outcome>) -> Result<Applied, SandboxStoreError> {
    match outcome {
        Ok(applied) => Ok(applied),
        Err(Outcome::Deposed) => Ok(Applied::Deposed),
        Err(Outcome::Failed(error)) => Err(unavailable(error)),
    }
}

fn current(tx: &mut dyn Tx, sandbox: &SandboxId) -> Result<Option<Revision>, SqlError> {
    tx.query_opt(
        "SELECT revision FROM sandbox_records WHERE sandbox = ?1",
        params![sandbox.as_str()],
    )?
    .map(|row| row.get::<u64>(0).map(Revision::new))
    .transpose()
}

fn next_revision(tx: &mut dyn Tx) -> Result<Revision, SqlError> {
    tx.execute("UPDATE sandbox_revision SET last = last + 1", params![])?;
    let last: u64 = tx
        .query_one("SELECT last FROM sandbox_revision", params![])?
        .get(0)?;
    Ok(Revision::new(last))
}

impl SandboxStore for SqlSandboxStore {
    fn raise(&self, epoch: Epoch) -> Result<Fenced, SandboxStoreError> {
        match self.store.raise(epoch) {
            Ok(()) => Ok(Fenced::Holds),
            Err(SqlError::Deposed) => Ok(Fenced::Deposed),
            Err(error) => Err(unavailable(error)),
        }
    }

    fn load(&self, sandbox: &SandboxId) -> Result<Option<Stored>, SandboxStoreError> {
        let row = self
            .store
            .read(|tx| {
                tx.query_opt(
                    "SELECT revision, body FROM sandbox_records WHERE sandbox = ?1",
                    params![sandbox.as_str()],
                )
            })
            .map_err(unavailable)?;
        row.map(|row| stored(&row)).transpose()
    }

    fn list(&self) -> Result<Vec<Stored>, SandboxStoreError> {
        let rows = self
            .store
            .read(|tx| {
                tx.query(
                    "SELECT revision, body FROM sandbox_records ORDER BY sandbox",
                    params![],
                )
            })
            .map_err(unavailable)?;
        rows.iter().map(stored).collect()
    }

    fn apply(
        &self,
        epoch: Epoch,
        sandbox: &SandboxId,
        expected: Option<Revision>,
        record: &SandboxRecord,
    ) -> Result<Applied, SandboxStoreError> {
        if &record.sandbox != sandbox || record.conversation != sandbox.conversation() {
            return Err(SandboxStoreError::Corrupt(format!(
                "record of {} for conversation {} written under {sandbox}",
                record.sandbox, record.conversation
            )));
        }
        let body = encode(record)?;
        settle(self.store.write_at(epoch, |tx| -> Result<Applied, Outcome> {
            let revision = next_revision(tx)?;
            if current(tx, sandbox)? != expected {
                return Ok(Applied::Conflict);
            }
            let changed = match expected {
                None => tx.execute(
                    "INSERT INTO sandbox_records(sandbox, revision, body) VALUES(?1, ?2, ?3) ON CONFLICT (sandbox) DO NOTHING",
                    params![sandbox.as_str(), revision.get(), body.clone()],
                )?,
                Some(previous) => tx.execute(
                    "UPDATE sandbox_records SET revision = ?1, body = ?2 WHERE sandbox = ?3 AND revision = ?4",
                    params![revision.get(), body.clone(), sandbox.as_str(), previous.get()],
                )?,
            };
            Ok(if changed == 1 {
                Applied::Committed(revision)
            } else {
                Applied::Conflict
            })
        }))
    }

    fn remove(
        &self,
        epoch: Epoch,
        sandbox: &SandboxId,
        expected: Revision,
    ) -> Result<Applied, SandboxStoreError> {
        settle(
            self.store
                .write_at(epoch, |tx| -> Result<Applied, Outcome> {
                    let changed = tx.execute(
                        "DELETE FROM sandbox_records WHERE sandbox = ?1 AND revision = ?2",
                        params![sandbox.as_str(), expected.get()],
                    )?;
                    Ok(if changed == 1 {
                        Applied::Committed(expected)
                    } else {
                        Applied::Conflict
                    })
                }),
        )
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Body {
    sandbox: String,
    conversation: String,
    store: String,
    generation: u64,
    state: State,
    snapshot: Option<Snapshot>,
    provider: Provider,
    spec_digest: String,
    last_active_ms: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "camelCase", deny_unknown_fields)]
enum State {
    Asleep,
    #[serde(rename_all = "camelCase")]
    Waking {
        asked_at_ms: u64,
        attempt: u32,
    },
    #[serde(rename_all = "camelCase")]
    Awake {
        instance: String,
        since_ms: u64,
    },
    #[serde(rename_all = "camelCase")]
    Stopping {
        asked_at_ms: u64,
    },
    Destroying,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Snapshot {
    id: String,
    generation: u64,
    bytes: u64,
    sha256: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Provider {
    Memory,
    LocalProcess,
    Cloudflare,
    FlyMachines,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unhex32(text: &str) -> Result<[u8; 32], SandboxStoreError> {
    let corrupt = || SandboxStoreError::Corrupt(format!("not a sha256: {text}"));
    if text.len() != 64 {
        return Err(corrupt());
    }
    let mut bytes = [0u8; 32];
    for (index, slot) in bytes.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&text[index * 2..index * 2 + 2], 16).map_err(|_| corrupt())?;
    }
    Ok(bytes)
}

fn encode(record: &SandboxRecord) -> Result<Vec<u8>, SandboxStoreError> {
    let body = Body {
        sandbox: record.sandbox.as_str().to_owned(),
        conversation: record.conversation.clone(),
        store: record.store.to_string(),
        generation: record.generation.get(),
        state: match record.state {
            SandboxState::Asleep => State::Asleep,
            SandboxState::Waking {
                asked_at_ms,
                attempt,
            } => State::Waking {
                asked_at_ms,
                attempt,
            },
            SandboxState::Awake { instance, since_ms } => State::Awake {
                instance: instance.to_string(),
                since_ms,
            },
            SandboxState::Stopping { asked_at_ms } => State::Stopping { asked_at_ms },
            SandboxState::Destroying => State::Destroying,
        },
        snapshot: record.snapshot.as_ref().map(|snapshot| Snapshot {
            id: snapshot.id.clone(),
            generation: snapshot.generation.get(),
            bytes: snapshot.bytes,
            sha256: hex(&snapshot.sha256),
        }),
        provider: match record.provider {
            ProviderKind::Memory => Provider::Memory,
            ProviderKind::LocalProcess => Provider::LocalProcess,
            ProviderKind::Cloudflare => Provider::Cloudflare,
            ProviderKind::FlyMachines => Provider::FlyMachines,
        },
        spec_digest: hex(&record.spec_digest),
        last_active_ms: record.last_active_ms,
    };
    serde_json::to_vec(&body).map_err(|error| SandboxStoreError::Corrupt(error.to_string()))
}

fn stored(row: &nessa_sql::Row) -> Result<Stored, SandboxStoreError> {
    let revision = Revision::new(row.get::<u64>(0).map_err(unavailable)?);
    let bytes: Vec<u8> = row.get(1).map_err(unavailable)?;
    Ok(Stored {
        revision,
        record: decode(&bytes)?,
    })
}

fn decode(bytes: &[u8]) -> Result<SandboxRecord, SandboxStoreError> {
    let corrupt = |detail: String| SandboxStoreError::Corrupt(detail);
    let body: Body = serde_json::from_slice(bytes).map_err(|error| corrupt(error.to_string()))?;
    let id = |error: crate::domain::SandboxIdError| corrupt(error.to_string());
    let generation = |value: u64| Generation::new(value).map_err(id);
    let record = SandboxRecord {
        sandbox: SandboxId::parse(&body.sandbox).map_err(id)?,
        conversation: body.conversation,
        store: StoreIncarnation::parse(&body.store).map_err(|error| corrupt(error.to_string()))?,
        generation: generation(body.generation)?,
        state: match body.state {
            State::Asleep => SandboxState::Asleep,
            State::Waking {
                asked_at_ms,
                attempt,
            } => SandboxState::Waking {
                asked_at_ms,
                attempt,
            },
            State::Awake { instance, since_ms } => SandboxState::Awake {
                instance: InstanceNonce::parse(&instance).map_err(id)?,
                since_ms,
            },
            State::Stopping { asked_at_ms } => SandboxState::Stopping { asked_at_ms },
            State::Destroying => SandboxState::Destroying,
        },
        snapshot: body
            .snapshot
            .map(|snapshot| -> Result<SnapshotRef, SandboxStoreError> {
                Ok(SnapshotRef {
                    id: snapshot.id,
                    generation: generation(snapshot.generation)?,
                    bytes: snapshot.bytes,
                    sha256: unhex32(&snapshot.sha256)?,
                })
            })
            .transpose()?,
        provider: match body.provider {
            Provider::Memory => ProviderKind::Memory,
            Provider::LocalProcess => ProviderKind::LocalProcess,
            Provider::Cloudflare => ProviderKind::Cloudflare,
            Provider::FlyMachines => ProviderKind::FlyMachines,
        },
        spec_digest: unhex32(&body.spec_digest)?,
        last_active_ms: body.last_active_ms,
    };
    if record.conversation != record.sandbox.conversation() {
        return Err(corrupt(format!(
            "{} stored for conversation {}",
            record.sandbox, record.conversation
        )));
    }
    Ok(record)
}
