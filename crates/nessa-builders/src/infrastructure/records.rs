use async_trait::async_trait;
use nessa_sql::{params, Row, SqlError, SqlSchema, SqlStore};

use crate::application::{ReleaseRecord, ReleaseRecords, Source};
use crate::domain::BuildersProblem;

pub const SCHEMA: SqlSchema = SqlSchema {
    name: "page_release_records",
    sqlite: "PRAGMA user_version = 1;
CREATE TABLE release_records(
    page TEXT NOT NULL,
    release TEXT NOT NULL,
    digest TEXT NOT NULL,
    taken INTEGER NOT NULL CHECK(taken IN (0, 1)),
    merges INTEGER,
    artifact TEXT,
    version INTEGER,
    note TEXT,
    PRIMARY KEY(page, release),
    CHECK((artifact IS NULL) = (version IS NULL)));",
    postgres: "CREATE TABLE release_records(
    page text NOT NULL,
    release text NOT NULL,
    digest text NOT NULL,
    taken bigint NOT NULL CHECK(taken IN (0, 1)),
    merges bigint,
    artifact text,
    version bigint,
    note text,
    PRIMARY KEY(page, release),
    CHECK((artifact IS NULL) = (version IS NULL)));",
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
        tokio::task::spawn_blocking(move || work(&store))
            .await
            .map_err(|_| BuildersProblem::StorageUnavailable)?
            .map_err(|_| BuildersProblem::StorageUnavailable)
    }
}

fn number(value: Option<i64>) -> Result<Option<u32>, SqlError> {
    value
        .map(|value| {
            u32::try_from(value)
                .map_err(|_| SqlError::Invalid("a version does not fit its type".into()))
        })
        .transpose()
}

fn record(row: &Row) -> Result<ReleaseRecord, SqlError> {
    let artifact: Option<String> = row.get(4)?;
    let version = number(row.get(5)?)?;
    let note: Option<String> = row.get(6)?;
    Ok(ReleaseRecord {
        release: row.get(0)?,
        digest: row.get(1)?,
        taken: row.get::<i64>(2)? == 1,
        merges: number(row.get(3)?)?,
        source: artifact.zip(version).map(|(artifact, version)| Source {
            artifact,
            version,
            note,
        }),
    })
}

#[async_trait]
impl ReleaseRecords for SqlReleaseRecords {
    async fn of(&self, page: &str) -> Result<Vec<ReleaseRecord>, BuildersProblem> {
        let page = page.to_owned();
        self.run(move |store| {
            store.read(|tx| {
                tx.query(
                    "SELECT release, digest, taken, merges, artifact, version, note \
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
                let taken = i64::from(record.taken);
                let merges = record.merges.map(i64::from);
                let artifact = record.source.as_ref().map(|source| source.artifact.clone());
                let version = record.source.as_ref().map(|source| i64::from(source.version));
                let note = record.source.and_then(|source| source.note);
                tx.execute(
                    "INSERT INTO release_records(page, release, digest, taken, merges, artifact, version, note) \
                     VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) \
                     ON CONFLICT(page, release) DO UPDATE SET \
                     merges = CASE WHEN excluded.taken = 1 THEN excluded.merges ELSE release_records.merges END, \
                     taken = CASE WHEN excluded.taken = 1 THEN 1 ELSE release_records.taken END, \
                     artifact = COALESCE(release_records.artifact, excluded.artifact), \
                     version = COALESCE(release_records.version, excluded.version), \
                     note = COALESCE(release_records.note, excluded.note)",
                    params![page, record.release, record.digest, taken, merges, artifact, version, note],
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
                tx.execute("DELETE FROM release_records WHERE page = ?1", params![page])?;
                Ok(())
            })
        })
        .await
    }
}
