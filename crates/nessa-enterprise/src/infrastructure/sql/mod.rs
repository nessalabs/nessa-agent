mod authority_audit;
mod codec;

pub use authority_audit::{decode_authority_audit, encode_authority_audit};

pub use codec::{decode_audit, decode_record, encode_audit, encode_record, CodecError};

use crate::application::{
    apply_in, found_in, holder_of_in, view_in, EnterpriseFeed, EnterpriseStore, StoreAnswer,
    StoreFacts, StoreRead, StoreTransaction, StoreUnavailable, ViewAnswer, Writes,
};
use crate::domain::{
    Actor, AuditEntry, Change, EnterpriseId, EnterpriseRecord, HeldMark, Permission, Revision,
};
use async_trait::async_trait;
use nessa_auth::application::ports::Clock;
use nessa_auth::domain::OrganizationId;
use nessa_data::{params, Dialect, SqlError, SqlSchema, SqlStore, Tx};
use std::sync::Arc;

pub const SCHEMA: SqlSchema = SqlSchema {
    name: "enterprise",
    sqlite: "PRAGMA user_version = 1;
CREATE TABLE enterprise_writes(
    singleton INTEGER PRIMARY KEY CHECK(singleton = 1),
    writes INTEGER NOT NULL CHECK(writes >= 0),
    entries INTEGER NOT NULL CHECK(entries >= 0));
INSERT INTO enterprise_writes(singleton, writes, entries) VALUES(1, 0, 0);
CREATE TABLE enterprise_ids(
    enterprise TEXT PRIMARY KEY);
CREATE TABLE enterprise_records(
    enterprise TEXT PRIMARY KEY REFERENCES enterprise_ids(enterprise),
    revision INTEGER NOT NULL CHECK(revision > 0),
    body BLOB NOT NULL);
CREATE TABLE enterprise_versions(
    enterprise TEXT NOT NULL REFERENCES enterprise_ids(enterprise),
    revision INTEGER NOT NULL CHECK(revision > 0),
    body BLOB NOT NULL,
    PRIMARY KEY(enterprise, revision));
CREATE TABLE enterprise_orgs(
    organization TEXT NOT NULL,
    enterprise TEXT NOT NULL REFERENCES enterprise_records(enterprise),
    PRIMARY KEY(organization, enterprise));
CREATE INDEX enterprise_orgs_by_enterprise ON enterprise_orgs(enterprise);
CREATE TABLE enterprise_audit(
    entry INTEGER PRIMARY KEY CHECK(entry > 0),
    enterprise TEXT NOT NULL REFERENCES enterprise_ids(enterprise),
    body BLOB NOT NULL);
CREATE INDEX enterprise_audit_by_enterprise ON enterprise_audit(enterprise, entry);
CREATE TABLE authority_audit(
    entry INTEGER PRIMARY KEY CHECK(entry > 0),
    body BLOB NOT NULL);",
    postgres: "CREATE TABLE enterprise_writes(
    singleton bigint PRIMARY KEY CHECK(singleton = 1),
    writes bigint NOT NULL CHECK(writes >= 0),
    entries bigint NOT NULL CHECK(entries >= 0));
INSERT INTO enterprise_writes(singleton, writes, entries) VALUES(1, 0, 0);
CREATE TABLE enterprise_ids(
    enterprise text PRIMARY KEY);
CREATE TABLE enterprise_records(
    enterprise text PRIMARY KEY REFERENCES enterprise_ids(enterprise),
    revision bigint NOT NULL CHECK(revision > 0),
    body bytea NOT NULL);
CREATE TABLE enterprise_versions(
    enterprise text NOT NULL REFERENCES enterprise_ids(enterprise),
    revision bigint NOT NULL CHECK(revision > 0),
    body bytea NOT NULL,
    PRIMARY KEY(enterprise, revision));
CREATE TABLE enterprise_orgs(
    organization text NOT NULL,
    enterprise text NOT NULL REFERENCES enterprise_records(enterprise),
    PRIMARY KEY(organization, enterprise));
CREATE INDEX enterprise_orgs_by_enterprise ON enterprise_orgs(enterprise);
CREATE TABLE enterprise_audit(
    entry bigint PRIMARY KEY CHECK(entry > 0),
    enterprise text NOT NULL REFERENCES enterprise_ids(enterprise),
    body bytea NOT NULL);
CREATE INDEX enterprise_audit_by_enterprise ON enterprise_audit(enterprise, entry);
CREATE TABLE authority_audit(
    entry bigint PRIMARY KEY CHECK(entry > 0),
    body bytea NOT NULL);",
    steps: &[],
};

#[derive(Clone)]
pub struct SqlEnterpriseStore {
    store: SqlStore,
    max_age_ms: u64,
    clock: Arc<dyn Clock>,
    unavailable_probe: Option<Arc<dyn Fn() -> bool + Send + Sync>>,
}

fn corrupt(error: CodecError) -> SqlError {
    SqlError::Conversion(error.0)
}

fn encode_checked(record: &EnterpriseRecord) -> Result<Vec<u8>, SqlError> {
    let body = encode_record(record).map_err(corrupt)?;
    if decode_record(&body).map_err(corrupt)? != *record {
        return Err(SqlError::Invalid(format!(
            "{} does not read back as written",
            record.id().as_str()
        )));
    }
    Ok(body)
}

fn decoded(rows: &[nessa_data::Row]) -> Result<Vec<EnterpriseRecord>, SqlError> {
    rows.iter()
        .map(|row| decode_record(&row.get::<Vec<u8>>(0)?).map_err(corrupt))
        .collect()
}

fn naming(
    tx: &mut dyn Tx,
    organization: &OrganizationId,
) -> Result<Vec<EnterpriseRecord>, SqlError> {
    let rows = tx.query(
        "SELECT r.body FROM enterprise_orgs o JOIN enterprise_records r \
         ON r.enterprise = o.enterprise WHERE o.organization = ?1",
        params![organization.as_str()],
    )?;
    decoded(&rows)
}

fn take_write_row(tx: &mut dyn Tx) -> Result<(), SqlError> {
    let taken = tx.execute(
        "UPDATE enterprise_writes SET writes = writes + 1 WHERE singleton = 1",
        params![],
    )?;
    if taken != 1 {
        return Err(SqlError::Invalid(
            "the enterprise write row is missing".into(),
        ));
    }
    Ok(())
}

fn hold_write_row(tx: &mut dyn Tx, dialect: Dialect) -> Result<(), SqlError> {
    let held = match dialect {
        Dialect::Postgres => {
            tx.query(
                "SELECT writes FROM enterprise_writes WHERE singleton = 1 FOR SHARE",
                params![],
            )?
            .len()
                == 1
        }
        Dialect::Sqlite => {
            tx.execute(
                "UPDATE enterprise_writes SET writes = writes WHERE singleton = 1",
                params![],
            )? == 1
        }
    };
    if !held {
        return Err(SqlError::Invalid(
            "the enterprise write row is missing".into(),
        ));
    }
    Ok(())
}

struct Writer<'a>(&'a mut dyn Tx);

impl Writer<'_> {
    fn keep_version(&mut self, record: &EnterpriseRecord, body: &[u8]) -> Result<(), SqlError> {
        self.0.execute(
            "INSERT INTO enterprise_versions(enterprise, revision, body) VALUES(?1, ?2, ?3)",
            params![record.id().as_str(), record.revision().get(), body.to_vec()],
        )?;
        Ok(())
    }

    fn index_orgs(&mut self, record: &EnterpriseRecord) -> Result<(), SqlError> {
        self.0.execute(
            "DELETE FROM enterprise_orgs WHERE enterprise = ?1",
            params![record.id().as_str()],
        )?;
        for row in record.orgs() {
            self.0.execute(
                "INSERT INTO enterprise_orgs(organization, enterprise) VALUES(?1, ?2)",
                params![row.organization().as_str(), record.id().as_str()],
            )?;
        }
        Ok(())
    }

    fn insert_new(&mut self, record: &EnterpriseRecord) -> Result<(), SqlError> {
        let body = encode_checked(record)?;
        self.0.execute(
            "INSERT INTO enterprise_ids(enterprise) VALUES(?1)",
            params![record.id().as_str()],
        )?;
        self.0.execute(
            "INSERT INTO enterprise_records(enterprise, revision, body) VALUES(?1, ?2, ?3)",
            params![record.id().as_str(), record.revision().get(), body.clone()],
        )?;
        self.keep_version(record, &body)?;
        self.index_orgs(record)
    }

    fn replace(&mut self, record: &EnterpriseRecord, before: Revision) -> Result<(), SqlError> {
        let body = encode_checked(record)?;
        let changed = self.0.execute(
            "UPDATE enterprise_records SET revision = ?1, body = ?2 \
             WHERE enterprise = ?3 AND revision = ?4",
            params![
                record.revision().get(),
                body.clone(),
                record.id().as_str(),
                before.get()
            ],
        )?;
        if changed != 1 {
            return Err(SqlError::Invalid(format!(
                "{} moved past revision {} under the write row",
                record.id().as_str(),
                before.get()
            )));
        }
        self.keep_version(record, &body)?;
        self.index_orgs(record)
    }

    fn retire(&mut self, enterprise: &EnterpriseId, read: Revision) -> Result<(), SqlError> {
        self.0.execute(
            "DELETE FROM enterprise_orgs WHERE enterprise = ?1",
            params![enterprise.as_str()],
        )?;
        let removed = self.0.execute(
            "DELETE FROM enterprise_records WHERE enterprise = ?1 AND revision = ?2",
            params![enterprise.as_str(), read.get()],
        )?;
        if removed != 1 {
            return Err(SqlError::Invalid(format!(
                "{} moved past revision {} before it was retired",
                enterprise.as_str(),
                read.get()
            )));
        }
        Ok(())
    }
}

impl StoreTransaction for Writer<'_> {
    type Error = SqlError;

    fn current(&mut self, enterprise: &EnterpriseId) -> Result<Option<EnterpriseRecord>, SqlError> {
        current(self.0, enterprise)
    }

    fn naming(&mut self, organization: &OrganizationId) -> Result<Vec<EnterpriseRecord>, SqlError> {
        naming(self.0, organization)
    }

    fn used(&mut self, enterprise: &EnterpriseId) -> Result<bool, SqlError> {
        Ok(self
            .0
            .query_opt(
                "SELECT enterprise FROM enterprise_ids WHERE enterprise = ?1",
                params![enterprise.as_str()],
            )?
            .is_some())
    }

    fn commit(&mut self, writes: Writes<'_>, entries: &[AuditEntry]) -> Result<(), SqlError> {
        if let Some((retired, read)) = writes.retire {
            self.retire(retired, read)?;
        }
        self.replace(writes.record, writes.before)?;
        if let Some(created) = writes.create {
            self.insert_new(created)?;
        }
        self.append(entries)
    }

    fn create(&mut self, record: &EnterpriseRecord, entry: &AuditEntry) -> Result<(), SqlError> {
        self.insert_new(record)?;
        self.append(std::slice::from_ref(entry))
    }

    fn append(&mut self, entries: &[AuditEntry]) -> Result<(), SqlError> {
        for entry in entries {
            let body = encode_audit(entry).map_err(corrupt)?;
            if decode_audit(&body).map_err(corrupt)? != *entry {
                return Err(SqlError::Invalid(format!(
                    "an audit entry on {} does not read back as written",
                    entry.enterprise().as_str()
                )));
            }
            self.0.execute(
                "UPDATE enterprise_writes SET entries = entries + 1 WHERE singleton = 1",
                params![],
            )?;
            let number: u64 = self
                .0
                .query_one(
                    "SELECT entries FROM enterprise_writes WHERE singleton = 1",
                    params![],
                )?
                .get(0)?;
            self.0.execute(
                "INSERT INTO enterprise_audit(entry, enterprise, body) VALUES(?1, ?2, ?3)",
                params![number, entry.enterprise().as_str(), body],
            )?;
        }
        Ok(())
    }
}

fn current(
    tx: &mut dyn Tx,
    enterprise: &EnterpriseId,
) -> Result<Option<EnterpriseRecord>, SqlError> {
    tx.query_opt(
        "SELECT body FROM enterprise_records WHERE enterprise = ?1",
        params![enterprise.as_str()],
    )?
    .map(|row| decode_record(&row.get::<Vec<u8>>(0)?).map_err(corrupt))
    .transpose()
}

struct Facts {
    actor: Actor,
    permission: Permission,
}

impl SqlEnterpriseStore {
    pub fn new(store: SqlStore, max_age_ms: u64, clock: Arc<dyn Clock>) -> Self {
        Self {
            store,
            max_age_ms,
            clock,
            unavailable_probe: None,
        }
    }

    pub fn with_unavailable_probe(mut self, probe: Arc<dyn Fn() -> bool + Send + Sync>) -> Self {
        self.unavailable_probe = Some(probe);
        self
    }

    fn is_unavailable(&self) -> bool {
        self.unavailable_probe.as_ref().is_some_and(|probe| probe())
    }

    async fn blocking<T: Send + 'static>(
        &self,
        work: impl FnOnce(&SqlStore) -> Result<T, SqlError> + Send + 'static,
    ) -> Result<T, StoreUnavailable> {
        let store = self.store.clone();
        match tokio::task::spawn_blocking(move || work(&store)).await {
            Ok(Ok(answer)) => Ok(answer),
            Ok(Err(error)) => {
                tracing::warn!(%error, "enterprise store could not answer");
                Err(StoreUnavailable)
            }
            Err(error) => {
                tracing::warn!(%error, "enterprise store task ended early");
                Err(StoreUnavailable)
            }
        }
    }

    #[cfg(feature = "eval")]
    pub async fn enterprise_ids(&self) -> StoreRead<Vec<EnterpriseId>> {
        self.blocking(move |store| {
            store.read(|tx| {
                tx.query(
                    "SELECT enterprise FROM enterprise_ids ORDER BY enterprise",
                    params![],
                )?
                .iter()
                .map(|row| {
                    EnterpriseId::new(row.get::<String>(0)?)
                        .map_err(|error| SqlError::Conversion(error.to_string()))
                })
                .collect()
            })
        })
        .await
    }
}

#[async_trait]
impl EnterpriseStore for SqlEnterpriseStore {
    async fn found(&self, record: EnterpriseRecord, actor: &Actor) -> StoreAnswer {
        if self.is_unavailable() {
            return StoreAnswer::Unavailable;
        }
        let actor = actor.clone();
        let clock = self.clock.clone();
        self.blocking(move |store| {
            store.write(|tx| {
                take_write_row(tx)?;
                let now_ms = clock.unix_milliseconds();
                found_in(&mut Writer(tx), &record, &actor, now_ms)
            })
        })
        .await
        .unwrap_or(StoreAnswer::Unavailable)
    }

    async fn read(&self, enterprise: &EnterpriseId) -> StoreRead<Option<EnterpriseRecord>> {
        let enterprise = enterprise.clone();
        self.blocking(move |store| store.read(|tx| current(tx, &enterprise)))
            .await
    }

    async fn holder_of(&self, organization: &OrganizationId) -> StoreRead<Option<EnterpriseId>> {
        let organization = organization.clone();
        self.blocking(move |store| store.read(|tx| holder_of_in(&mut Writer(tx), &organization)))
            .await
    }

    async fn apply(
        &self,
        enterprise: &EnterpriseId,
        expected: Revision,
        change: &Change,
        facts: StoreFacts<'_>,
    ) -> StoreAnswer {
        if self.is_unavailable() {
            return StoreAnswer::Unavailable;
        }
        let enterprise = enterprise.clone();
        let change = change.clone();
        let facts = Facts {
            actor: facts.actor.clone(),
            permission: facts.permission,
        };
        let max_age_ms = self.max_age_ms;
        let clock = self.clock.clone();
        self.blocking(move |store| {
            store.write(|tx| {
                take_write_row(tx)?;
                let now_ms = clock.unix_milliseconds();
                apply_in(
                    &mut Writer(tx),
                    &enterprise,
                    expected,
                    &change,
                    &StoreFacts {
                        actor: &facts.actor,
                        permission: facts.permission,
                    },
                    now_ms,
                    max_age_ms,
                )
            })
        })
        .await
        .unwrap_or(StoreAnswer::Unavailable)
    }

    async fn audit(&self, enterprise: &EnterpriseId) -> StoreRead<Vec<AuditEntry>> {
        let enterprise = enterprise.clone();
        self.blocking(move |store| {
            store.read(|tx| {
                tx.query(
                    "SELECT body FROM enterprise_audit WHERE enterprise = ?1 ORDER BY entry",
                    params![enterprise.as_str()],
                )?
                .iter()
                .map(|row| decode_audit(&row.get::<Vec<u8>>(0)?).map_err(corrupt))
                .collect()
            })
        })
        .await
    }

    async fn record_at(
        &self,
        enterprise: &EnterpriseId,
        revision: Revision,
    ) -> StoreRead<Option<EnterpriseRecord>> {
        let enterprise = enterprise.clone();
        self.blocking(move |store| {
            store.read(|tx| {
                tx.query_opt(
                    "SELECT body FROM enterprise_versions WHERE enterprise = ?1 AND revision = ?2",
                    params![enterprise.as_str(), revision.get()],
                )?
                .map(|row| decode_record(&row.get::<Vec<u8>>(0)?).map_err(corrupt))
                .transpose()
            })
        })
        .await
    }

    async fn leaving(
        &self,
    ) -> StoreRead<Vec<(EnterpriseId, OrganizationId, crate::domain::Milliseconds)>> {
        self.blocking(move |store| {
            store.read(|tx| {
                let rows = tx.query("SELECT body FROM enterprise_records", params![])?;
                let mut out = Vec::new();
                for record in decoded(&rows)? {
                    for row in record.orgs() {
                        if row.state() == crate::domain::OrgState::Leaving {
                            if let Some(due) = row.leave_due_at_ms() {
                                out.push((record.id().clone(), row.organization().clone(), due));
                            }
                        }
                    }
                }
                Ok(out)
            })
        })
        .await
    }
}

#[async_trait]
impl EnterpriseFeed for SqlEnterpriseStore {
    async fn view(
        &self,
        organization: &OrganizationId,
        after: Option<HeldMark>,
        now_ms: u64,
    ) -> ViewAnswer {
        let organization = organization.clone();
        let max_age_ms = self.max_age_ms;
        self.blocking(move |store| {
            let dialect = store.dialect();
            store.read_locking(|tx| {
                hold_write_row(tx, dialect)?;
                view_in(
                    &mut Writer(tx),
                    &organization,
                    after.as_ref(),
                    now_ms,
                    max_age_ms,
                )
            })
        })
        .await
        .unwrap_or(ViewAnswer::Unavailable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        EnterpriseName, EnterpriseOfOne, IdentitySource, MembershipSource, OrgKeys, OrgName,
    };
    use nessa_auth_pairing::domain::pairing::DeviceKey;

    fn solo() -> EnterpriseRecord {
        EnterpriseRecord::of_one(EnterpriseOfOne {
            id: EnterpriseId::new("solo-o1").unwrap(),
            name: EnterpriseName::new("o1").unwrap(),
            identity: IdentitySource {
                issuer: crate::domain::Issuer::new("https://sign-in.example").unwrap(),
                client: crate::domain::ClientId::new("nessa").unwrap(),
                membership: MembershipSource::TokenClaim,
            },
            organization: OrganizationId::new("o1").unwrap(),
            organization_name: OrgName::new("o1").unwrap(),
            keys: OrgKeys::new(vec![DeviceKey::new([1; DeviceKey::LENGTH])]).unwrap(),
            origin: None,
        })
    }

    #[test]
    fn a_retire_at_a_revision_the_writer_did_not_read_commits_nothing() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("enterprise").join("authority.sqlite");
        nessa_local_storage::create_directory(path.parent().unwrap()).unwrap();
        let store = SqlStore::sqlite(&path, SCHEMA, nessa_data::Epoch::FIRST).unwrap();
        let record = solo();
        let founded = store
            .write(|tx| {
                take_write_row(tx)?;
                found_in(&mut Writer(tx), &record, &Actor::Authority, 0)
            })
            .unwrap();
        assert_eq!(founded, StoreAnswer::Committed(Revision::FIRST));
        let stale = Revision::new(2).unwrap();
        let retired = store.write(|tx| Writer(tx).retire(record.id(), stale));
        assert!(retired.is_err());
        let held = store.read(|tx| current(tx, record.id())).unwrap();
        assert_eq!(held, Some(record.clone()));
        let orgs: u64 = store
            .read(|tx| {
                tx.query_one(
                    "SELECT COUNT(*) FROM enterprise_orgs WHERE enterprise = ?1",
                    params![record.id().as_str()],
                )?
                .get(0)
            })
            .unwrap();
        assert_eq!(orgs, 1);
    }
}
