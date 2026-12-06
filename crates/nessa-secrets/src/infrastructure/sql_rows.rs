use std::sync::Arc;

use nessa_deployment::Epoch;
use nessa_sql::{params, Row, SqlError, SqlReader, SqlSchema, SqlStore, Tx};

use crate::{
    application::{SealedReads, SealedRow, SealedRows, SecretError},
    domain::{ScopeClass, SecretApplied, SecretRef, SecretRevision},
};

pub const SCHEMA: SqlSchema = SqlSchema {
    name: "secrets",
    sqlite: "PRAGMA user_version = 1;
CREATE TABLE secret_revision(
    singleton INTEGER PRIMARY KEY CHECK(singleton = 1),
    last INTEGER NOT NULL CHECK(last >= 0));
INSERT INTO secret_revision(singleton, last) VALUES(1, 0);
CREATE TABLE secrets(
    scope TEXT NOT NULL,
    subject TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK(revision > 0),
    class TEXT NOT NULL,
    wrapped BLOB NOT NULL,
    nonce BLOB NOT NULL,
    ciphertext BLOB NOT NULL,
    public BLOB NOT NULL,
    PRIMARY KEY(scope, subject));",
    postgres: "CREATE TABLE secret_revision(
    singleton bigint PRIMARY KEY CHECK(singleton = 1),
    last bigint NOT NULL CHECK(last >= 0));
INSERT INTO secret_revision(singleton, last) VALUES(1, 0);
CREATE TABLE secrets(
    scope text NOT NULL,
    subject text NOT NULL,
    revision bigint NOT NULL CHECK(revision > 0),
    class text NOT NULL,
    wrapped bytea NOT NULL,
    nonce bytea NOT NULL,
    ciphertext bytea NOT NULL,
    public bytea NOT NULL,
    PRIMARY KEY(scope, subject));",
};

fn unavailable(error: SqlError) -> SecretError {
    SecretError::Unavailable(error.to_string())
}

const LOAD: &str =
    "SELECT revision, class, wrapped, nonce, ciphertext, public FROM secrets WHERE scope = ?1 AND subject = ?2";

fn stored(at: &SecretRef, row: &Row) -> Result<(SecretRevision, SealedRow), SecretError> {
    let read = || -> Result<(u64, String, SealedRow), SqlError> {
        Ok((
            row.get(0)?,
            row.get(1)?,
            SealedRow {
                class: ScopeClass::Org,
                wrapped: row.get(2)?,
                nonce: row.get(3)?,
                ciphertext: row.get(4)?,
                public: row.get(5)?,
            },
        ))
    };
    let (revision, class, sealed) =
        read().map_err(|error| SecretError::Corrupt(format!("{at}: {error}")))?;
    let class = ScopeClass::parse(&class)
        .ok_or_else(|| SecretError::Corrupt(format!("{at}: key class {class:?}")))?;
    Ok((SecretRevision::new(revision), SealedRow { class, ..sealed }))
}

fn load(tx: &mut dyn Tx, at: &SecretRef) -> Result<Option<Row>, SqlError> {
    tx.query_opt(LOAD, params![at.scope().as_str(), at.subject()])
}

#[derive(Clone)]
pub struct SqlSealedReads {
    reader: SqlReader,
}

impl SqlSealedReads {
    pub fn new(reader: SqlReader) -> Self {
        Self { reader }
    }
}

impl SealedReads for SqlSealedReads {
    fn load(&self, at: &SecretRef) -> Result<Option<(SecretRevision, SealedRow)>, SecretError> {
        self.reader
            .read(|tx| load(tx, at))
            .map_err(unavailable)?
            .map(|row| stored(at, &row))
            .transpose()
    }
}

#[derive(Clone)]
pub struct SqlSealedRows {
    store: SqlStore,
}

impl SqlSealedRows {
    pub fn new(store: SqlStore) -> Self {
        Self { store }
    }
}

impl SealedReads for SqlSealedRows {
    fn load(&self, at: &SecretRef) -> Result<Option<(SecretRevision, SealedRow)>, SecretError> {
        SqlSealedReads::new(self.store.reader()).load(at)
    }
}

fn current(tx: &mut dyn Tx, at: &SecretRef) -> Result<SecretRevision, SqlError> {
    Ok(tx
        .query_opt(
            "SELECT revision FROM secrets WHERE scope = ?1 AND subject = ?2",
            params![at.scope().as_str(), at.subject()],
        )?
        .map(|row| row.get::<u64>(0))
        .transpose()?
        .map_or(SecretRevision::ABSENT, SecretRevision::new))
}

fn next_revision(tx: &mut dyn Tx) -> Result<SecretRevision, SqlError> {
    tx.execute("UPDATE secret_revision SET last = last + 1", params![])?;
    let last: u64 = tx
        .query_one("SELECT last FROM secret_revision", params![])?
        .get(0)?;
    Ok(SecretRevision::new(last))
}

fn write(
    tx: &mut dyn Tx,
    at: &SecretRef,
    expected: SecretRevision,
    row: Option<&SealedRow>,
) -> Result<SecretApplied, SqlError> {
    let revision = next_revision(tx)?;
    let found = current(tx, at)?;
    if found != expected {
        return Ok(SecretApplied::Stale(found));
    }
    let scope = at.scope().as_str();
    let changed = match row {
        None => tx.execute(
            "DELETE FROM secrets WHERE scope = ?1 AND subject = ?2 AND revision = ?3",
            params![scope, at.subject(), expected.get()],
        )?,
        Some(row) if expected == SecretRevision::ABSENT => tx.execute(
            "INSERT INTO secrets(scope, subject, revision, class, wrapped, nonce, ciphertext, public) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) ON CONFLICT (scope, subject) DO NOTHING",
            params![
                scope,
                at.subject(),
                revision.get(),
                row.class.as_str(),
                row.wrapped.clone(),
                row.nonce.clone(),
                row.ciphertext.clone(),
                row.public.clone()
            ],
        )?,
        Some(row) => tx.execute(
            "UPDATE secrets SET revision = ?1, class = ?2, wrapped = ?3, nonce = ?4, ciphertext = ?5, public = ?6 WHERE scope = ?7 AND subject = ?8 AND revision = ?9",
            params![
                revision.get(),
                row.class.as_str(),
                row.wrapped.clone(),
                row.nonce.clone(),
                row.ciphertext.clone(),
                row.public.clone(),
                scope,
                at.subject(),
                expected.get()
            ],
        )?,
    };
    Ok(match (changed, row) {
        (1, Some(_)) => SecretApplied::Applied(revision),
        (1, None) => SecretApplied::Applied(SecretRevision::ABSENT),
        _ => SecretApplied::Stale(current(tx, at)?),
    })
}

impl SealedRows for SqlSealedRows {
    fn apply(
        &self,
        epoch: Epoch,
        at: &SecretRef,
        expected: SecretRevision,
        row: Option<&SealedRow>,
    ) -> Result<SecretApplied, SecretError> {
        match self
            .store
            .write_at(epoch, |tx| write(tx, at, expected, row))
        {
            Ok(applied) => Ok(applied),
            Err(SqlError::Deposed) => Ok(SecretApplied::Deposed),
            Err(error) => Err(unavailable(error)),
        }
    }

    fn reads(self: Arc<Self>) -> Arc<dyn SealedReads> {
        self
    }
}
