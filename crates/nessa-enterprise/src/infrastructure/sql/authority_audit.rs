use super::{take_write_row, SqlEnterpriseStore};
use crate::application::{operator_of, AuditAppended, AuthorityAudit, StoreRead};
use crate::domain::{
    AuditNumber, AuthorityAppend, AuthorityAuditEntry, AuthorityEvent, AuthorityHistory,
    AuthorityRotation, ImpossibleAuthorityAudit, NotMade,
};
use crate::infrastructure::wire::{device_key, encode_bytes, milliseconds};
use async_trait::async_trait;
use nessa_deployment::application::Initiator;
use nessa_deployment::Epoch;
use nessa_sql::{params, SqlError, Tx};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredRotation {
    from: String,
    to: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
enum StoredEvent {
    #[serde(rename_all = "camelCase")]
    RotationAsked { from: String },
    #[serde(rename_all = "camelCase")]
    KeyRotated {
        asked: u64,
        epoch: u64,
        rotation: StoredRotation,
        before: u64,
        after: u64,
    },
    #[serde(rename_all = "camelCase")]
    RotationNotMade { asked: u64, reason: String },
    #[serde(rename_all = "camelCase")]
    RotationFound {
        asked: Option<u64>,
        epoch: Option<u64>,
        rotation: StoredRotation,
    },
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredEntry {
    at_ms: u64,
    initiator: Option<String>,
    event: StoredEvent,
}

fn corrupt(why: impl Into<String>) -> SqlError {
    SqlError::Conversion(why.into())
}

fn stored_rotation(rotation: &AuthorityRotation) -> StoredRotation {
    StoredRotation {
        from: encode_bytes(rotation.from.bytes()),
        to: encode_bytes(rotation.to.bytes()),
    }
}

fn rotation(stored: StoredRotation) -> Result<AuthorityRotation, SqlError> {
    Ok(AuthorityRotation {
        from: device_key(&stored.from, "from").map_err(|error| corrupt(error.0))?,
        to: device_key(&stored.to, "to").map_err(|error| corrupt(error.0))?,
    })
}

fn number(value: u64) -> Result<AuditNumber, SqlError> {
    AuditNumber::new(value).ok_or_else(|| corrupt("an audit number starts at 1"))
}

fn epoch(value: u64) -> Result<Epoch, SqlError> {
    Epoch::new(value).map_err(|error| corrupt(error.to_string()))
}

fn reason_text(reason: NotMade) -> &'static str {
    match reason {
        NotMade::Moved => "moved",
        NotMade::Deposed => "deposed",
        NotMade::Unavailable => "unavailable",
    }
}

fn reason(text: &str) -> Result<NotMade, SqlError> {
    match text {
        "moved" => Ok(NotMade::Moved),
        "deposed" => Ok(NotMade::Deposed),
        "unavailable" => Ok(NotMade::Unavailable),
        other => Err(corrupt(format!("unknown reason {other}"))),
    }
}

fn stored_event(event: &AuthorityEvent) -> StoredEvent {
    match event {
        AuthorityEvent::RotationAsked { from } => StoredEvent::RotationAsked {
            from: encode_bytes(from.bytes()),
        },
        AuthorityEvent::KeyRotated {
            asked,
            epoch,
            rotation,
            before,
            after,
        } => StoredEvent::KeyRotated {
            asked: asked.get(),
            epoch: epoch.get(),
            rotation: stored_rotation(rotation),
            before: *before,
            after: *after,
        },
        AuthorityEvent::RotationNotMade { asked, reason } => StoredEvent::RotationNotMade {
            asked: asked.get(),
            reason: reason_text(*reason).into(),
        },
        AuthorityEvent::RotationFound {
            asked,
            epoch,
            rotation,
        } => StoredEvent::RotationFound {
            asked: asked.map(AuditNumber::get),
            epoch: epoch.map(Epoch::get),
            rotation: stored_rotation(rotation),
        },
    }
}

fn event(stored: StoredEvent) -> Result<AuthorityEvent, SqlError> {
    Ok(match stored {
        StoredEvent::RotationAsked { from } => AuthorityEvent::RotationAsked {
            from: device_key(&from, "from").map_err(|error| corrupt(error.0))?,
        },
        StoredEvent::KeyRotated {
            asked,
            epoch: stored_epoch,
            rotation: stored,
            before,
            after,
        } => AuthorityEvent::KeyRotated {
            asked: number(asked)?,
            epoch: epoch(stored_epoch)?,
            rotation: rotation(stored)?,
            before,
            after,
        },
        StoredEvent::RotationNotMade {
            asked,
            reason: text,
        } => AuthorityEvent::RotationNotMade {
            asked: number(asked)?,
            reason: reason(&text)?,
        },
        StoredEvent::RotationFound {
            asked,
            epoch: stored_epoch,
            rotation: stored,
        } => AuthorityEvent::RotationFound {
            asked: asked.map(number).transpose()?,
            epoch: stored_epoch.map(epoch).transpose()?,
            rotation: rotation(stored)?,
        },
    })
}

pub fn encode_authority_audit(entry: &AuthorityAuditEntry) -> Result<Vec<u8>, SqlError> {
    serde_json::to_vec(&StoredEntry {
        at_ms: entry.at_ms(),
        initiator: entry
            .initiator()
            .map(|initiator| initiator.as_str().to_owned()),
        event: stored_event(entry.event()),
    })
    .map_err(|error| corrupt(error.to_string()))
}

pub fn decode_authority_audit(bytes: &[u8]) -> Result<AuthorityAuditEntry, SqlError> {
    let stored: StoredEntry =
        serde_json::from_slice(bytes).map_err(|error| corrupt(error.to_string()))?;
    let initiator = stored
        .initiator
        .map(|text| {
            Initiator::recorded(&text)
                .map(|initiator| operator_of(&initiator))
                .ok_or_else(|| corrupt("an initiator names an operator"))
        })
        .transpose()?;
    Ok(AuthorityAuditEntry::stamped(
        AuthorityAppend::new(initiator, event(stored.event)?),
        milliseconds(stored.at_ms).map_err(|error| corrupt(error.0))?,
    ))
}

fn history(tx: &mut dyn Tx) -> Result<AuthorityHistory, SqlError> {
    let entries = tx
        .query(
            "SELECT entry, body FROM authority_audit ORDER BY entry",
            params![],
        )?
        .iter()
        .enumerate()
        .map(|(index, row)| {
            let entry: u64 = row.get(0)?;
            if u64::try_from(index).ok().and_then(|at| at.checked_add(1)) != Some(entry) {
                return Err(corrupt("the authority audit has a gap"));
            }
            decode_authority_audit(&row.get::<Vec<u8>>(1)?)
        })
        .collect::<Result<Vec<_>, _>>()?;
    AuthorityHistory::restored(entries).map_err(|ImpossibleAuthorityAudit(why)| corrupt(why))
}

enum Written {
    Appended(Vec<AuditNumber>),
    Refused(ImpossibleAuthorityAudit),
}

#[async_trait]
impl AuthorityAudit for SqlEnterpriseStore {
    async fn append(&self, appends: Vec<AuthorityAppend>) -> AuditAppended {
        let clock = self.clock.clone();
        let store = self.store.clone();
        let written = tokio::task::spawn_blocking(move || {
            store.write(|tx| {
                take_write_row(tx)?;
                let mut held = history(tx)?;
                let at_ms = clock.unix_milliseconds();
                let mut rows = Vec::new();
                for append in appends {
                    let entry = AuthorityAuditEntry::stamped(append, at_ms);
                    let body = encode_authority_audit(&entry)?;
                    if decode_authority_audit(&body)? != entry {
                        return Err(SqlError::Invalid(
                            "an authority audit entry does not read back as written".into(),
                        ));
                    }
                    match held.append(entry) {
                        Ok(number) => rows.push((number, body)),
                        Err(impossible) => return Ok(Written::Refused(impossible)),
                    }
                }
                for (number, body) in &rows {
                    tx.execute(
                        "INSERT INTO authority_audit(entry, body) VALUES(?1, ?2)",
                        params![number.get(), body.clone()],
                    )?;
                }
                Ok(Written::Appended(
                    rows.into_iter().map(|(number, _)| number).collect(),
                ))
            })
        })
        .await;
        match written {
            Ok(Ok(Written::Appended(number))) => AuditAppended::Appended(number),
            Ok(Ok(Written::Refused(impossible))) => AuditAppended::Refused(impossible),
            Ok(Err(SqlError::Deposed)) => AuditAppended::Deposed,
            Ok(Err(error)) => {
                tracing::warn!(%error, "authority audit could not append");
                AuditAppended::Unavailable
            }
            Err(error) => {
                tracing::warn!(%error, "authority audit task ended early");
                AuditAppended::Unavailable
            }
        }
    }

    async fn read(&self) -> StoreRead<AuthorityHistory> {
        self.blocking(|store| store.read(history)).await
    }
}
