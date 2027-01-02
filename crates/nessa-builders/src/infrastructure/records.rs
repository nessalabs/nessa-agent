use async_trait::async_trait;
use nessa_data::{params, Row, SqlError, SqlSchema, SqlStep, SqlStore};

use crate::application::{KeptRequest, KeptRequests, ReleaseRecord, ReleaseRecords, TakenRecord};
use crate::domain::BuildersProblem;

const MOST_KEPT_REQUESTS: i64 = 2_000;

const BUILDERS_AUDIT_STEP: SqlStep = SqlStep {
    from: 1,
    sqlite: "CREATE TABLE IF NOT EXISTS builders_audit(
    record_id TEXT PRIMARY KEY,
    observed_at_ms INTEGER NOT NULL,
    operation_id TEXT NOT NULL,
    body TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS builders_audit_by_time ON builders_audit(observed_at_ms, record_id);
PRAGMA user_version = 2;",
    postgres: "CREATE TABLE IF NOT EXISTS builders_audit(
    record_id text COLLATE \"C\" PRIMARY KEY,
    observed_at_ms bigint NOT NULL,
    operation_id text NOT NULL,
    body text NOT NULL);
CREATE INDEX IF NOT EXISTS builders_audit_by_time ON builders_audit(observed_at_ms, record_id);",
};

pub const SCHEMA: SqlSchema = SqlSchema {
    name: "page_release_records",
    sqlite: "PRAGMA user_version = 2;
CREATE TABLE release_records(
    page TEXT NOT NULL,
    release TEXT NOT NULL,
    digest TEXT NOT NULL,
    was_live INTEGER NOT NULL,
    PRIMARY KEY(page, release));
CREATE TABLE taken_records(
    page TEXT NOT NULL,
    artifact TEXT NOT NULL,
    over INTEGER NOT NULL,
    release TEXT NOT NULL,
    digest TEXT NOT NULL,
    merges INTEGER,
    PRIMARY KEY(page, artifact, over, release));
CREATE TABLE kept_requests(
    key TEXT PRIMARY KEY,
    seq INTEGER NOT NULL UNIQUE,
    ask TEXT NOT NULL,
    plan TEXT NOT NULL,
    answer TEXT);
CREATE TABLE builders_audit(
    record_id TEXT PRIMARY KEY,
    observed_at_ms INTEGER NOT NULL,
    operation_id TEXT NOT NULL,
    body TEXT NOT NULL);
CREATE INDEX builders_audit_by_time ON builders_audit(observed_at_ms, record_id);",
    postgres: "CREATE TABLE release_records(
    page text NOT NULL,
    release text NOT NULL,
    digest text NOT NULL,
    was_live bigint NOT NULL,
    PRIMARY KEY(page, release));
CREATE TABLE taken_records(
    page text NOT NULL,
    artifact text NOT NULL,
    over bigint NOT NULL,
    release text NOT NULL,
    digest text NOT NULL,
    merges bigint,
    PRIMARY KEY(page, artifact, over, release));
CREATE TABLE kept_requests(
    key text PRIMARY KEY,
    seq bigint NOT NULL UNIQUE,
    ask text NOT NULL,
    plan text NOT NULL,
    answer text);
CREATE TABLE IF NOT EXISTS builders_audit(
    record_id text COLLATE \"C\" PRIMARY KEY,
    observed_at_ms bigint NOT NULL,
    operation_id text NOT NULL,
    body text NOT NULL);
CREATE INDEX IF NOT EXISTS builders_audit_by_time ON builders_audit(observed_at_ms, record_id);",
    steps: &[BUILDERS_AUDIT_STEP],
};

#[derive(Clone)]
pub struct SqlReleaseRecords {
    store: SqlStore,
}

impl SqlReleaseRecords {
    #[must_use]
    pub fn new(store: SqlStore) -> Self {
        Self { store }
    }

    async fn run<Answer: Send + 'static>(
        &self,
        work: impl FnOnce(&SqlStore) -> Result<Answer, SqlError> + Send + 'static,
    ) -> Result<Answer, BuildersProblem> {
        let store = self.store.clone();
        nessa_telemetry::blocking(move || work(&store))
            .await
            .map_err(|_| BuildersProblem::StorageUnavailable)?
            .map_err(|_| BuildersProblem::StorageUnavailable)
    }
}

fn misfit() -> SqlError {
    SqlError::Invalid("a version does not fit its type".into())
}

fn number(value: Option<i64>) -> Result<Option<u32>, SqlError> {
    value
        .map(|value| u32::try_from(value).map_err(|_| misfit()))
        .transpose()
}

fn record(row: &Row) -> Result<ReleaseRecord, SqlError> {
    Ok(ReleaseRecord {
        release: row.get(0)?,
        digest: row.get(1)?,
        was_live: row.get::<i64>(2)? != 0,
    })
}

#[async_trait]
impl ReleaseRecords for SqlReleaseRecords {
    async fn of(&self, page: &str) -> Result<Vec<ReleaseRecord>, BuildersProblem> {
        let page = page.to_owned();
        self.run(move |store| {
            store.read(|tx| {
                tx.query(
                    "SELECT release, digest, was_live \
                     FROM release_records WHERE page = ?1 ORDER BY release",
                    params![page],
                )?
                .iter()
                .map(record)
                .collect()
            })
        })
        .await
    }

    async fn keep(&self, page: &str, record: &ReleaseRecord) -> Result<(), BuildersProblem> {
        let page = page.to_owned();
        let record = record.clone();
        self.run(move |store| {
            store.write(|tx| {
                tx.execute(
                    "INSERT INTO release_records(page, release, digest, was_live) \
                     VALUES(?1, ?2, ?3, ?4) \
                     ON CONFLICT(page, release) DO UPDATE SET \
                     was_live = CASE WHEN excluded.was_live = 1 THEN 1 \
                     ELSE release_records.was_live END",
                    params![
                        page,
                        record.release,
                        record.digest,
                        i64::from(record.was_live)
                    ],
                )?;
                Ok(())
            })
        })
        .await
    }

    async fn taken(&self, page: &str, artifact: &str) -> Result<Vec<TakenRecord>, BuildersProblem> {
        let page = page.to_owned();
        let artifact = artifact.to_owned();
        self.run(move |store| {
            store.read(|tx| {
                tx.query(
                    "SELECT over, release, digest, merges FROM taken_records \
                     WHERE page = ?1 AND artifact = ?2 ORDER BY over, release",
                    params![page, artifact],
                )?
                .iter()
                .map(|row| {
                    Ok(TakenRecord {
                        artifact: artifact.clone(),
                        over: u32::try_from(row.get::<i64>(0)?).map_err(|_| misfit())?,
                        release: row.get(1)?,
                        digest: row.get(2)?,
                        merges: number(row.get(3)?)?,
                    })
                })
                .collect()
            })
        })
        .await
    }

    async fn keep_taken(&self, page: &str, record: &TakenRecord) -> Result<(), BuildersProblem> {
        let page = page.to_owned();
        let record = record.clone();
        self.run(move |store| {
            store.write(|tx| {
                tx.execute(
                    "INSERT INTO taken_records(page, artifact, over, release, digest, merges) \
                     VALUES(?1, ?2, ?3, ?4, ?5, ?6) \
                     ON CONFLICT(page, artifact, over, release) DO UPDATE SET merges = excluded.merges",
                    params![
                        page,
                        record.artifact,
                        i64::from(record.over),
                        record.release,
                        record.digest,
                        record.merges.map(i64::from)
                    ],
                )?;
                Ok(())
            })
        })
        .await
    }

    async fn forget(&self, page: &str) -> Result<(), BuildersProblem> {
        let page = page.to_owned();
        self.run(move |store| {
            store.write(|tx| {
                tx.execute(
                    "DELETE FROM release_records WHERE page = ?1",
                    params![page.clone()],
                )?;
                tx.execute("DELETE FROM taken_records WHERE page = ?1", params![page])?;
                Ok(())
            })
        })
        .await
    }
}

fn kept(row: &Row) -> Result<KeptRequest, SqlError> {
    Ok(KeptRequest {
        ask: row.get(0)?,
        plan: row.get(1)?,
        answer: row.get(2)?,
    })
}

const KEPT: &str = "SELECT ask, plan, answer FROM kept_requests WHERE key = ?1";

#[async_trait]
impl KeptRequests for SqlReleaseRecords {
    async fn find(&self, key: &str) -> Result<Option<KeptRequest>, BuildersProblem> {
        let key = key.to_owned();
        self.run(move |store| {
            store.read(|tx| tx.query(KEPT, params![key])?.first().map(kept).transpose())
        })
        .await
    }

    async fn begin(
        &self,
        key: &str,
        ask: &str,
        plan: &str,
    ) -> Result<KeptRequest, BuildersProblem> {
        let begun = KeptRequest {
            ask: ask.to_owned(),
            plan: plan.to_owned(),
            answer: None,
        };
        let key = key.to_owned();
        self.run(move |store| {
            store.write(|tx| {
                if let Some(row) = tx.query(KEPT, params![key.clone()])?.first() {
                    return kept(row);
                }
                let last: i64 = tx
                    .query("SELECT COALESCE(MAX(seq), 0) FROM kept_requests", params![])?
                    .first()
                    .map_or(Ok(0), |row| row.get(0))?;
                tx.execute(
                    "INSERT INTO kept_requests(key, seq, ask, plan) VALUES(?1, ?2, ?3, ?4)",
                    params![key.clone(), last + 1, begun.ask.clone(), begun.plan.clone()],
                )?;
                tx.execute(
                    "DELETE FROM kept_requests WHERE seq <= ?1",
                    params![last + 1 - MOST_KEPT_REQUESTS],
                )?;
                Ok(begun.clone())
            })
        })
        .await
    }

    async fn finish(&self, key: &str, answer: &str) -> Result<String, BuildersProblem> {
        let key = key.to_owned();
        let answer = answer.to_owned();
        self.run(move |store| {
            store.write(|tx| {
                tx.execute(
                    "UPDATE kept_requests SET answer = ?2 WHERE key = ?1 AND answer IS NULL",
                    params![key.clone(), answer.clone()],
                )?;
                tx.query(KEPT, params![key.clone()])?
                    .first()
                    .map(kept)
                    .transpose()
            })
        })
        .await?
        .and_then(|request| request.answer)
        .ok_or(BuildersProblem::StorageUnavailable)
    }

    async fn forget(&self, key: &str) -> Result<(), BuildersProblem> {
        let key = key.to_owned();
        self.run(move |store| {
            store.write(|tx| {
                tx.execute(
                    "DELETE FROM kept_requests WHERE key = ?1",
                    params![key.clone()],
                )?;
                Ok(())
            })
        })
        .await
    }
}
