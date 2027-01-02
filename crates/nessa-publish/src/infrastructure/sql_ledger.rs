use std::path::Path;

use async_trait::async_trait;
use nessa_cloud_contract::PageReach;
use nessa_data::{params, Row, SqlError, SqlSchema, SqlStep, SqlStore};
use nessa_publish_core::{Request, Switch};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use tokio::sync::watch;

use crate::application::{Ledger, LedgerUnavailable};
use crate::domain::{
    Access, Asked, Making, Moving, PageRecord, PageSlot, ReleaseNote, RequestRecord,
};

pub(super) const PAGES_AUDIT_SQLITE: &str = "CREATE TABLE IF NOT EXISTS pages_audit (
    id TEXT PRIMARY KEY,
    observed_at_ms INTEGER NOT NULL,
    operation_id TEXT NOT NULL,
    body TEXT NOT NULL
) STRICT;
CREATE INDEX IF NOT EXISTS pages_audit_by_time ON pages_audit (observed_at_ms, id);
PRAGMA user_version = 2;";

const PAGES_AUDIT_STEP: SqlStep = SqlStep {
    from: 1,
    sqlite: PAGES_AUDIT_SQLITE,
    postgres: "CREATE TABLE IF NOT EXISTS pages_audit (
    id text COLLATE \"C\" PRIMARY KEY,
    observed_at_ms bigint NOT NULL,
    operation_id text NOT NULL,
    body text NOT NULL
);
CREATE INDEX IF NOT EXISTS pages_audit_by_time ON pages_audit (observed_at_ms, id);",
};

pub const SCHEMA: SqlSchema = SqlSchema {
    name: "pages",
    sqlite: include_str!("ledger.sql"),
    postgres: include_str!("ledger.postgres.sql"),
    steps: &[PAGES_AUDIT_STEP],
};

const PAGE: &str = "SELECT artifact, making, page, kind, access, moving, was_public, owner, role, \
                    chosen_by FROM pages WHERE account = ?1";

pub struct SqlLedger {
    store: SqlStore,
    changes: watch::Sender<()>,
}

impl SqlLedger {
    #[must_use]
    pub fn new(store: SqlStore) -> Self {
        Self {
            store,
            changes: watch::Sender::new(()),
        }
    }

    async fn with<Answer, Work>(&self, work: Work) -> Result<Answer, LedgerUnavailable>
    where
        Answer: Send + 'static,
        Work: FnOnce(&SqlStore) -> Result<Answer, SqlError> + Send + 'static,
    {
        let store = self.store.clone();
        nessa_telemetry::blocking(move || work(&store))
            .await
            .map_err(|_| LedgerUnavailable)?
            .map_err(|error| {
                tracing::error!(%error, "the record of published pages could not be read or written");
                LedgerUnavailable
            })
    }
}

fn text<Value: Serialize>(value: &Value) -> Result<String, SqlError> {
    serde_json::to_string(value).map_err(|error| SqlError::Conversion(error.to_string()))
}

fn value<Value: DeserializeOwned>(row: &Row, column: usize) -> Result<Value, SqlError> {
    from_text(&row.get::<String>(column)?)
}

fn from_text<Value: DeserializeOwned>(held: &str) -> Result<Value, SqlError> {
    serde_json::from_str(held).map_err(|error| SqlError::Conversion(error.to_string()))
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "Access", tag = "mode", rename_all = "camelCase")]
enum AccessShape {
    Public { name: String },
    Link,
    Private,
}

#[derive(Serialize, Deserialize)]
struct KeptAccess(#[serde(with = "AccessShape")] Access);

fn access_of(record: &PageRecord) -> Access {
    match record.reach {
        PageReach::Public => Access::Public {
            name: record.name.clone().unwrap_or_default(),
        },
        PageReach::Link => Access::Link,
        PageReach::Private => Access::Private,
    }
}

fn slot(row: &Row) -> Result<PageSlot, SqlError> {
    let KeptAccess(access) = value(row, 4)?;
    if let Some(request) = row.get::<Option<String>>(1)? {
        return Ok(PageSlot::Making(Making {
            request,
            kind: value(row, 3)?,
            access,
        }));
    }
    Ok(PageSlot::Page(PageRecord {
        artifact: row.get(0)?,
        page: row.get(2)?,
        kind: value(row, 3)?,
        reach: access.reach(),
        name: access.name().filter(|name| !name.is_empty()),
        moving: row
            .get::<Option<String>>(5)?
            .map(|held| from_text(&held))
            .transpose()?
            .map(|(KeptAccess(access), revision)| Moving { access, revision }),
        was_public: row.get(6)?,
        owner: row.get(7)?,
        role: value(row, 8)?,
        chosen_by: row.get(9)?,
    }))
}

fn page(slot: PageSlot) -> Option<PageRecord> {
    match slot {
        PageSlot::Page(record) => Some(record),
        PageSlot::Empty | PageSlot::Making(_) => None,
    }
}

fn request(row: &Row) -> Result<RequestRecord, SqlError> {
    let state: String = row.get(1)?;
    let switch = || {
        Ok::<_, SqlError>(Switch {
            page: row.get(2)?,
            revision: row.get::<Option<u64>>(3)?.unwrap_or_default(),
            release: row.get(4)?,
            from_draft: row.get(9)?,
        })
    };
    Ok(RequestRecord {
        input: row.get(0)?,
        state: match state.as_str() {
            "switching" => Request::Switching(switch()?),
            "published" => Request::Published(switch()?),
            "refused" => Request::Refused,
            _ => Request::New,
        },
        version: row.get(5)?,
        live_before: row.get(6)?,
        moved: row.get(7)?,
        again: true,
        account: row.get(8)?,
    })
}

#[async_trait]
impl Ledger for SqlLedger {
    fn changes(&self) -> watch::Receiver<()> {
        self.changes.subscribe()
    }

    async fn slot(&self, account: &str, artifact: &str) -> Result<PageSlot, LedgerUnavailable> {
        let (account, artifact) = (account.to_owned(), artifact.to_owned());
        self.with(move |store| {
            store.read(|tx| {
                let row = tx.query_opt(
                    &format!("{PAGE} AND artifact = ?2"),
                    params![account, artifact],
                )?;
                Ok(row
                    .as_ref()
                    .map(slot)
                    .transpose()?
                    .unwrap_or(PageSlot::Empty))
            })
        })
        .await
    }

    async fn page(
        &self,
        account: &str,
        page_id: &str,
    ) -> Result<Option<PageRecord>, LedgerUnavailable> {
        let (account, page_id) = (account.to_owned(), page_id.to_owned());
        self.with(move |store| {
            store.read(|tx| {
                let row =
                    tx.query_opt(&format!("{PAGE} AND page = ?2"), params![account, page_id])?;
                Ok(row.as_ref().map(slot).transpose()?.and_then(page))
            })
        })
        .await
    }

    async fn pages(&self, account: &str) -> Result<Vec<PageRecord>, LedgerUnavailable> {
        let account = account.to_owned();
        self.with(move |store| {
            store.read(|tx| {
                let rows = tx.query(
                    &format!("{PAGE} AND page IS NOT NULL ORDER BY artifact"),
                    params![account],
                )?;
                let found: Vec<PageSlot> = rows.iter().map(slot).collect::<Result<_, _>>()?;
                Ok(found.into_iter().filter_map(page).collect())
            })
        })
        .await
    }

    async fn save_making(
        &self,
        account: &str,
        artifact: &str,
        making: &Making,
    ) -> Result<(), LedgerUnavailable> {
        let (account, artifact, making) = (account.to_owned(), artifact.to_owned(), making.clone());
        self.with(move |store| {
            let kind = text(&making.kind)?;
            let access = text(&KeptAccess(making.access))?;
            store.write(|tx| {
                tx.execute(
                    "INSERT INTO pages (account, artifact, making, kind, access, was_public, owner, role, chosen_by) \
                     VALUES (?1, ?2, ?3, ?4, ?5, 0, '', '', ?3) \
                     ON CONFLICT (account, artifact) DO UPDATE SET \
                     making = excluded.making, kind = excluded.kind, access = excluded.access \
                     WHERE pages.page IS NULL",
                    params![account, artifact, making.request, kind, access],
                )?;
                Ok(())
            })
        })
        .await
    }

    async fn forget_making(
        &self,
        account: &str,
        artifact: &str,
        request: &str,
    ) -> Result<(), LedgerUnavailable> {
        let (account, artifact, request) =
            (account.to_owned(), artifact.to_owned(), request.to_owned());
        self.with(move |store| {
            store.write(|tx| {
                tx.execute(
                    "DELETE FROM pages WHERE account = ?1 AND artifact = ?2 AND making = ?3",
                    params![account, artifact, request],
                )?;
                Ok(())
            })
        })
        .await
    }

    async fn save_page(&self, account: &str, record: &PageRecord) -> Result<(), LedgerUnavailable> {
        let (account, record) = (account.to_owned(), record.clone());
        self.with(move |store| {
            let kind = text(&record.kind)?;
            let access = text(&KeptAccess(access_of(&record)))?;
            let moving = record
                .moving
                .as_ref()
                .map(|moving| text(&(KeptAccess(moving.access.clone()), moving.revision)))
                .transpose()?;
            let role = text(&record.role)?;
            store.write(|tx| {
                tx.execute(
                    "INSERT INTO pages \
                     (account, artifact, page, kind, access, moving, was_public, owner, role, chosen_by) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10) \
                     ON CONFLICT (account, artifact) DO UPDATE SET \
                     making = NULL, page = excluded.page, kind = excluded.kind, \
                     access = excluded.access, moving = excluded.moving, \
                     was_public = excluded.was_public, owner = excluded.owner, role = excluded.role, \
                     chosen_by = excluded.chosen_by",
                    params![
                        account,
                        record.artifact,
                        record.page,
                        kind,
                        access,
                        moving,
                        record.was_public,
                        record.owner,
                        role,
                        record.chosen_by
                    ],
                )?;
                Ok(())
            })
        })
        .await?;
        self.changes.send_replace(());
        Ok(())
    }

    async fn give_page_to(
        &self,
        account: &str,
        page: &str,
        artifact: &str,
    ) -> Result<(), LedgerUnavailable> {
        let (account, page, artifact) = (account.to_owned(), page.to_owned(), artifact.to_owned());
        self.with(move |store| {
            store.write(|tx| {
                tx.execute(
                    "UPDATE pages SET artifact = ?3 WHERE account = ?1 AND page = ?2",
                    params![account, page, artifact],
                )?;
                Ok(())
            })
        })
        .await?;
        self.changes.send_replace(());
        Ok(())
    }

    async fn forget_page(&self, account: &str, page: &str) -> Result<(), LedgerUnavailable> {
        let (account, page) = (account.to_owned(), page.to_owned());
        self.with(move |store| {
            store.write(|tx| {
                tx.execute(
                    "DELETE FROM releases WHERE account = ?1 AND page = ?2",
                    params![account, page],
                )?;
                tx.execute(
                    "DELETE FROM pages WHERE account = ?1 AND page = ?2",
                    params![account, page],
                )?;
                Ok(())
            })
        })
        .await?;
        self.changes.send_replace(());
        Ok(())
    }

    async fn request(&self, asked: &str) -> Result<Option<RequestRecord>, LedgerUnavailable> {
        let asked = asked.to_owned();
        self.with(move |store| {
            store.read(|tx| {
                let row = tx.query_opt(
                    "SELECT input, state, page, revision, release, version, live_before, moved, \
                     account, from_draft FROM requests WHERE request = ?1",
                    params![asked],
                )?;
                row.as_ref().map(request).transpose()
            })
        })
        .await
    }

    async fn claim(&self, asked: &str, record: &RequestRecord) -> Result<bool, LedgerUnavailable> {
        let (asked, record) = (asked.to_owned(), record.clone());
        self.with(move |store| {
            store.write(|tx| {
                let claimed = tx.execute(
                    "INSERT INTO requests (request, account, input, state, version, live_before, moved) \
                     VALUES (?1, ?2, ?3, 'new', ?4, ?5, ?6) ON CONFLICT (request) DO NOTHING",
                    params![
                        asked,
                        record.account,
                        record.input,
                        record.version,
                        record.live_before,
                        record.moved
                    ],
                )?;
                Ok(claimed == 1)
            })
        })
        .await
    }

    async fn save_request(
        &self,
        asked: &str,
        record: &RequestRecord,
    ) -> Result<(), LedgerUnavailable> {
        let (asked, record) = (asked.to_owned(), record.clone());
        self.with(move |store| {
            let (state, switch) = match &record.state {
                Asked::New => ("new", None),
                Asked::Switching(switch) => ("switching", Some(switch)),
                Asked::Published(switch) => ("published", Some(switch)),
                Asked::Refused => ("refused", None),
            };
            let page = switch.map(|switch| switch.page.as_str());
            let revision = switch.map(|switch| switch.revision);
            let release = switch.map(|switch| switch.release.as_str());
            let from_draft = switch.is_some_and(|switch| switch.from_draft);
            store.write(|tx| {
                let changed = tx.execute(
                    "UPDATE requests SET state = ?4, page = ?5, revision = ?6, release = ?7, \
                     version = ?8, live_before = ?9, moved = ?10, from_draft = ?11 \
                     WHERE request = ?1 AND account = ?2 AND input = ?3",
                    params![
                        asked,
                        record.account,
                        record.input,
                        state,
                        page,
                        revision,
                        release,
                        record.version,
                        record.live_before,
                        record.moved,
                        from_draft
                    ],
                )?;
                match changed {
                    1 => Ok(()),
                    changed => Err(SqlError::Invalid(format!(
                        "save_request expected 1 row, changed {changed}"
                    ))),
                }
            })
        })
        .await
    }

    async fn releases(
        &self,
        account: &str,
        page: &str,
    ) -> Result<Vec<ReleaseNote>, LedgerUnavailable> {
        let (account, page) = (account.to_owned(), page.to_owned());
        self.with(move |store| {
            store.read(|tx| {
                tx.query(
                    "SELECT release, artifact, version, note FROM releases \
                     WHERE account = ?1 AND page = ?2",
                    params![account, page],
                )?
                .iter()
                .map(|row| {
                    Ok(ReleaseNote {
                        release: row.get(0)?,
                        artifact: row.get(1)?,
                        version: row.get(2)?,
                        note: row.get(3)?,
                    })
                })
                .collect()
            })
        })
        .await
    }

    async fn save_release(
        &self,
        account: &str,
        page: &str,
        note: &ReleaseNote,
    ) -> Result<(), LedgerUnavailable> {
        let (account, page, note) = (account.to_owned(), page.to_owned(), note.clone());
        self.with(move |store| {
            store.write(|tx| {
                tx.execute(
                    "INSERT INTO releases (account, page, release, artifact, version, note) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
                     ON CONFLICT (account, page, release) DO NOTHING",
                    params![
                        account,
                        page,
                        note.release,
                        note.artifact,
                        note.version,
                        note.note
                    ],
                )?;
                Ok(())
            })
        })
        .await
    }

    async fn next_seen(&self, account: &str) -> Result<u64, LedgerUnavailable> {
        let account = account.to_owned();
        self.with(move |store| {
            store.write(|tx| {
                let row = tx.query_one(
                    "INSERT INTO seen (account, count) VALUES (?1, 1) \
                     ON CONFLICT (account) DO UPDATE SET count = seen.count + 1 RETURNING count",
                    params![account],
                )?;
                row.get(0)
            })
        })
        .await
    }
}

fn same_path(left: &Path, right: &Path) -> bool {
    left == right
        || matches!(
            (std::fs::canonicalize(left), std::fs::canonicalize(right)),
            (Ok(a), Ok(b)) if a == b
        )
}

pub fn migrate_legacy_sqlite(
    store: &SqlStore,
    legacy_path: &Path,
    store_place: &Path,
) -> Result<bool, SqlError> {
    if !legacy_path.exists() || same_path(legacy_path, store_place) {
        return Ok(false);
    }
    let rows = super::ledger::read_legacy_rows(legacy_path)?;
    store.write(|tx| {
        for row in &rows.pages {
            tx.execute(
                "INSERT INTO pages \
                 (account, artifact, making, page, kind, access, moving, chosen_by, \
                  was_public, owner, role) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11) \
                 ON CONFLICT DO NOTHING",
                params![
                    row.account,
                    row.artifact,
                    row.making,
                    row.page,
                    row.kind,
                    row.access,
                    row.moving,
                    row.chosen_by,
                    row.was_public,
                    row.owner,
                    row.role
                ],
            )?;
        }
        for row in &rows.requests {
            tx.execute(
                "INSERT INTO requests \
                 (request, account, input, state, page, revision, release, from_draft, \
                  version, live_before, moved) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11) \
                 ON CONFLICT (request) DO NOTHING",
                params![
                    row.request,
                    row.account,
                    row.input,
                    row.state,
                    row.page,
                    row.revision,
                    row.release,
                    row.from_draft,
                    row.version,
                    row.live_before,
                    row.moved
                ],
            )?;
        }
        for row in &rows.releases {
            tx.execute(
                "INSERT INTO releases (account, page, release, artifact, version, note) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
                 ON CONFLICT (account, page, release) DO NOTHING",
                params![
                    row.account,
                    row.page,
                    row.release,
                    row.artifact,
                    row.version,
                    row.note
                ],
            )?;
        }
        for (account, count) in &rows.seen {
            tx.execute(
                "INSERT INTO seen (account, count) VALUES (?1, ?2) \
                 ON CONFLICT (account) DO UPDATE SET count = CASE \
                 WHEN excluded.count > seen.count THEN excluded.count \
                 ELSE seen.count END",
                params![account, count],
            )?;
        }
        Ok::<(), SqlError>(())
    })?;
    let archived = legacy_path.with_extension("sqlite3.migrated");
    if let Err(error) = std::fs::rename(legacy_path, &archived) {
        tracing::warn!(
            %error,
            path = %legacy_path.display(),
            "migrated legacy pages ledger, but could not archive the old file"
        );
    }
    Ok(true)
}
