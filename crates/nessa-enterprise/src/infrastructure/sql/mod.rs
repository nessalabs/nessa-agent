mod codec;

pub use codec::{decode_audit, decode_record, encode_audit, encode_record, CodecError};

use crate::application::{
    EnterpriseFeed, EnterpriseStore, StoreAnswer, StoreFacts, StoreRead, StoreUnavailable,
    ViewAnswer,
};
use crate::domain::{
    decide, found, holder_among, not_modified, view_for, Actor, AuditEntry, AuditedRequest, Change,
    ChangeFacts, Commit, Decision, EnterpriseId, EnterpriseRecord, HeldMark, OrgHolder, Permission,
    Refusal, Revision,
};
use async_trait::async_trait;
use nessa_auth::domain::OrganizationId;
use nessa_sql::{params, SqlError, SqlSchema, SqlStore, Tx};
use std::cell::RefCell;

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
CREATE INDEX enterprise_audit_by_enterprise ON enterprise_audit(enterprise, entry);",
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
CREATE INDEX enterprise_audit_by_enterprise ON enterprise_audit(enterprise, entry);",
};

#[derive(Clone)]
pub struct SqlEnterpriseStore {
    store: SqlStore,
    max_age_ms: u64,
}

fn corrupt(error: CodecError) -> SqlError {
    SqlError::Conversion(error.0)
}

fn take_write_row(tx: &mut dyn Tx) -> Result<(), SqlError> {
    tx.execute(
        "UPDATE enterprise_writes SET writes = writes + 1 WHERE singleton = 1",
        params![],
    )?;
    Ok(())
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

fn holder(tx: &mut dyn Tx, organization: &OrganizationId) -> Result<OrgHolder, SqlError> {
    let records = tx
        .query(
            "SELECT r.body FROM enterprise_orgs o JOIN enterprise_records r \
             ON r.enterprise = o.enterprise WHERE o.organization = ?1 ORDER BY r.enterprise",
            params![organization.as_str()],
        )?
        .iter()
        .map(|row| decode_record(&row.get::<Vec<u8>>(0)?).map_err(corrupt))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(holder_among(organization, &records))
}

fn used(tx: &mut dyn Tx, enterprise: &EnterpriseId) -> Result<bool, SqlError> {
    Ok(tx
        .query_opt(
            "SELECT enterprise FROM enterprise_ids WHERE enterprise = ?1",
            params![enterprise.as_str()],
        )?
        .is_some())
}

fn keep_version(tx: &mut dyn Tx, record: &EnterpriseRecord, body: &[u8]) -> Result<(), SqlError> {
    tx.execute(
        "INSERT INTO enterprise_versions(enterprise, revision, body) VALUES(?1, ?2, ?3)",
        params![record.id().as_str(), record.revision().get(), body.to_vec()],
    )?;
    Ok(())
}

fn index_orgs(tx: &mut dyn Tx, record: &EnterpriseRecord) -> Result<(), SqlError> {
    tx.execute(
        "DELETE FROM enterprise_orgs WHERE enterprise = ?1",
        params![record.id().as_str()],
    )?;
    for row in record.orgs() {
        tx.execute(
            "INSERT INTO enterprise_orgs(organization, enterprise) VALUES(?1, ?2)",
            params![row.organization().as_str(), record.id().as_str()],
        )?;
    }
    Ok(())
}

fn insert_new(tx: &mut dyn Tx, record: &EnterpriseRecord) -> Result<(), SqlError> {
    let body = encode_record(record).map_err(corrupt)?;
    tx.execute(
        "INSERT INTO enterprise_ids(enterprise) VALUES(?1)",
        params![record.id().as_str()],
    )?;
    tx.execute(
        "INSERT INTO enterprise_records(enterprise, revision, body) VALUES(?1, ?2, ?3)",
        params![record.id().as_str(), record.revision().get(), body.clone()],
    )?;
    keep_version(tx, record, &body)?;
    index_orgs(tx, record)
}

fn replace(tx: &mut dyn Tx, record: &EnterpriseRecord, before: Revision) -> Result<(), SqlError> {
    let body = encode_record(record).map_err(corrupt)?;
    let changed = tx.execute(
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
    keep_version(tx, record, &body)?;
    index_orgs(tx, record)
}

fn retire(tx: &mut dyn Tx, enterprise: &EnterpriseId) -> Result<(), SqlError> {
    tx.execute(
        "DELETE FROM enterprise_orgs WHERE enterprise = ?1",
        params![enterprise.as_str()],
    )?;
    let removed = tx.execute(
        "DELETE FROM enterprise_records WHERE enterprise = ?1",
        params![enterprise.as_str()],
    )?;
    if removed != 1 {
        return Err(SqlError::Invalid(format!(
            "{} was not current when it was retired",
            enterprise.as_str()
        )));
    }
    Ok(())
}

fn append(tx: &mut dyn Tx, entries: &[AuditEntry]) -> Result<(), SqlError> {
    for entry in entries {
        let body = encode_audit(entry).map_err(corrupt)?;
        tx.execute(
            "UPDATE enterprise_writes SET entries = entries + 1 WHERE singleton = 1",
            params![],
        )?;
        let number: u64 = tx
            .query_one(
                "SELECT entries FROM enterprise_writes WHERE singleton = 1",
                params![],
            )?
            .get(0)?;
        tx.execute(
            "INSERT INTO enterprise_audit(entry, enterprise, body) VALUES(?1, ?2, ?3)",
            params![number, entry.enterprise().as_str(), body],
        )?;
    }
    Ok(())
}

fn persist(
    tx: &mut dyn Tx,
    commit: &Commit,
    before: Revision,
    entries: &[AuditEntry],
) -> Result<Option<Refusal>, SqlError> {
    if let Some(created) = &commit.create {
        if used(tx, created.id())? {
            return Ok(Some(Refusal::EnterpriseIdTaken));
        }
    }
    if let Some(retired) = &commit.retire {
        retire(tx, retired)?;
    }
    replace(tx, &commit.record, before)?;
    if let Some(created) = &commit.create {
        insert_new(tx, created)?;
    }
    append(tx, entries)?;
    Ok(None)
}

struct Facts {
    actor: Actor,
    permission: Permission,
    now_ms: u64,
}

fn apply_in(
    tx: &mut dyn Tx,
    enterprise: &EnterpriseId,
    expected: Revision,
    change: &Change,
    facts: &Facts,
) -> Result<StoreAnswer, SqlError> {
    take_write_row(tx)?;
    let Some(record) = current(tx, enterprise)? else {
        return Ok(StoreAnswer::UnknownEnterprise);
    };
    let cell = RefCell::new(tx);
    let failure = RefCell::new(None);
    let decision = {
        let ask =
            |organization: &OrganizationId| match holder(&mut **cell.borrow_mut(), organization) {
                Ok(found) => found,
                Err(error) => {
                    failure.borrow_mut().get_or_insert(error);
                    OrgHolder::Unknown
                }
            };
        decide(
            &record,
            expected,
            change,
            &ChangeFacts {
                actor: &facts.actor,
                permission: facts.permission,
                now_ms: facts.now_ms,
                holder: &ask,
            },
        )
    };
    if let Some(error) = failure.into_inner() {
        return Err(error);
    }
    let tx = cell.into_inner();
    let request = AuditedRequest {
        enterprise,
        before: record.revision(),
        actor: &facts.actor,
        change,
        permission: facts.permission,
        at_ms: facts.now_ms,
    };
    let refusal = match decision {
        Decision::Committed(commit) => {
            let entries = request.committed(&commit);
            match persist(tx, &commit, record.revision(), &entries)? {
                None => return Ok(StoreAnswer::Committed(commit.record.revision())),
                Some(refusal) => refusal,
            }
        }
        Decision::Unchanged => return Ok(StoreAnswer::Unchanged),
        Decision::Conflict => return Ok(StoreAnswer::Conflict),
        Decision::Refused(refusal) => refusal,
    };
    append(tx, &[request.refused(refusal)])?;
    Ok(StoreAnswer::Refused(refusal))
}

fn found_in(
    tx: &mut dyn Tx,
    record: &EnterpriseRecord,
    actor: &Actor,
    now_ms: u64,
) -> Result<StoreAnswer, SqlError> {
    take_write_row(tx)?;
    if used(tx, record.id())? {
        return Ok(StoreAnswer::Refused(Refusal::EnterpriseIdTaken));
    }
    let cell = RefCell::new(tx);
    let failure = RefCell::new(None);
    let checked = {
        let ask =
            |organization: &OrganizationId| match holder(&mut **cell.borrow_mut(), organization) {
                Ok(found) => found,
                Err(error) => {
                    failure.borrow_mut().get_or_insert(error);
                    OrgHolder::Unknown
                }
            };
        found(record, &ask)
    };
    if let Some(error) = failure.into_inner() {
        return Err(error);
    }
    if let Err(refusal) = checked {
        return Ok(StoreAnswer::Refused(refusal));
    }
    let tx = cell.into_inner();
    insert_new(tx, record)?;
    append(
        tx,
        &[AuditEntry::founded(
            record.id().clone(),
            record.revision(),
            actor.clone(),
            now_ms,
        )],
    )?;
    Ok(StoreAnswer::Committed(record.revision()))
}

fn view_in(
    tx: &mut dyn Tx,
    organization: &OrganizationId,
    after: Option<&HeldMark>,
    now_ms: u64,
    max_age_ms: u64,
) -> Result<ViewAnswer, SqlError> {
    let records = tx
        .query(
            "SELECT r.body FROM enterprise_orgs o JOIN enterprise_records r \
             ON r.enterprise = o.enterprise WHERE o.organization = ?1 ORDER BY r.enterprise",
            params![organization.as_str()],
        )?
        .iter()
        .map(|row| decode_record(&row.get::<Vec<u8>>(0)?).map_err(corrupt))
        .collect::<Result<Vec<_>, _>>()?;
    let Some(enterprise) = holder_among(organization, &records).enterprise().cloned() else {
        return Ok(ViewAnswer::NotHeld);
    };
    let Some(record) = records.iter().find(|record| record.id() == &enterprise) else {
        return Ok(ViewAnswer::NotHeld);
    };
    if not_modified(after, record, now_ms, max_age_ms) {
        return Ok(ViewAnswer::NotModified);
    }
    Ok(match view_for(record, organization, now_ms, max_age_ms) {
        Some(view) => ViewAnswer::View(Box::new(view)),
        None => ViewAnswer::NotHeld,
    })
}

impl SqlEnterpriseStore {
    pub fn new(store: SqlStore, max_age_ms: u64) -> Self {
        Self { store, max_age_ms }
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
}

#[async_trait]
impl EnterpriseStore for SqlEnterpriseStore {
    async fn found(&self, record: EnterpriseRecord, actor: &Actor, now_ms: u64) -> StoreAnswer {
        let actor = actor.clone();
        self.blocking(move |store| store.write(|tx| found_in(tx, &record, &actor, now_ms)))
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
        self.blocking(move |store| {
            store.read(|tx| Ok(holder(tx, &organization)?.enterprise().cloned()))
        })
        .await
    }

    async fn apply(
        &self,
        enterprise: &EnterpriseId,
        expected: Revision,
        change: &Change,
        facts: StoreFacts<'_>,
    ) -> StoreAnswer {
        let enterprise = enterprise.clone();
        let change = change.clone();
        let facts = Facts {
            actor: facts.actor.clone(),
            permission: facts.permission,
            now_ms: facts.now_ms,
        };
        self.blocking(move |store| {
            store.write(|tx| apply_in(tx, &enterprise, expected, &change, &facts))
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
            store.read(|tx| view_in(tx, &organization, after.as_ref(), now_ms, max_age_ms))
        })
        .await
        .unwrap_or(ViewAnswer::Unavailable)
    }
}
