use std::sync::Arc;

use nessa_data::{params, Row, SqlError, SqlReader, SqlSchema, SqlStore, Tx};
use nessa_deployment_core::Epoch;

use crate::{
    application::{SealedReads, SealedRow, SealedRows, SecretError},
    domain::{SecretApplied, SecretRef, SecretRevision},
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
    wrapped BLOB NOT NULL,
    nonce BLOB NOT NULL,
    ciphertext BLOB NOT NULL,
    PRIMARY KEY(scope, subject));",
    postgres: "CREATE TABLE secret_revision(
    singleton bigint PRIMARY KEY CHECK(singleton = 1),
    last bigint NOT NULL CHECK(last >= 0));
INSERT INTO secret_revision(singleton, last) VALUES(1, 0);
CREATE TABLE secrets(
    scope text NOT NULL,
    subject text NOT NULL,
    revision bigint NOT NULL CHECK(revision > 0),
    wrapped bytea NOT NULL,
    nonce bytea NOT NULL,
    ciphertext bytea NOT NULL,
    PRIMARY KEY(scope, subject));",
    steps: &[],
};

fn unavailable(error: SqlError) -> SecretError {
    SecretError::Unavailable(error.to_string())
}

const LOAD: &str =
    "SELECT revision, wrapped, nonce, ciphertext FROM secrets WHERE scope = ?1 AND subject = ?2";

fn stored(at: &SecretRef, row: &Row) -> Result<(SecretRevision, SealedRow), SecretError> {
    let read = || -> Result<(SecretRevision, SealedRow), SqlError> {
        Ok((
            SecretRevision::new(row.get(0)?),
            SealedRow {
                wrapped: row.get(1)?,
                nonce: row.get(2)?,
                ciphertext: row.get(3)?,
            },
        ))
    };
    read().map_err(|error| SecretError::Corrupt(format!("{at}: {error}")))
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
        match self.reader.read(|tx| load(tx, at)) {
            Ok(row) => row.map(|row| stored(at, &row)).transpose(),
            Err(SqlError::Unopened) => Ok(None),
            Err(error) => Err(unavailable(error)),
        }
    }
}

#[derive(Clone)]
pub struct SqlSealedRows {
    store: SqlStore,
    reads: SqlSealedReads,
}

impl SqlSealedRows {
    pub fn new(store: SqlStore) -> Self {
        let reads = SqlSealedReads::new(store.reader());
        Self { store, reads }
    }
}

impl SealedReads for SqlSealedRows {
    fn load(&self, at: &SecretRef) -> Result<Option<(SecretRevision, SealedRow)>, SecretError> {
        self.reads.load(at)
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
    tx.execute("UPDATE secret_revision SET last = last", params![])?;
    let found = current(tx, at)?;
    if found != expected {
        return Ok(SecretApplied::Stale(found));
    }
    let scope = at.scope().as_str();
    let Some(row) = row else {
        tx.execute(
            "DELETE FROM secrets WHERE scope = ?1 AND subject = ?2",
            params![scope, at.subject()],
        )?;
        return Ok(SecretApplied::Applied(SecretRevision::ABSENT));
    };
    let revision = next_revision(tx)?;
    tx.execute(
        "INSERT INTO secrets(scope, subject, revision, wrapped, nonce, ciphertext) VALUES(?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT (scope, subject) DO UPDATE SET revision = excluded.revision, wrapped = excluded.wrapped, nonce = excluded.nonce, ciphertext = excluded.ciphertext",
        params![
            scope,
            at.subject(),
            revision.get(),
            row.wrapped.clone(),
            row.nonce.clone(),
            row.ciphertext.clone()
        ],
    )?;
    Ok(SecretApplied::Applied(revision))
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
