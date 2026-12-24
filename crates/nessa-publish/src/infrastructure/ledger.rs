use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use nessa_local_database::{
    open,
    rusqlite::{self, params, Connection, OptionalExtension, Row},
    OpenError, Schema,
};
use nessa_publish_core::{Request, Switch};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use tokio::sync::watch;

use crate::application::{Ledger, LedgerUnavailable};
use crate::domain::{
    Access, Asked, Making, Moving, PageRecord, PageSlot, ReleaseNote, RequestRecord,
};
use nessa_cloud_contract::PageReach;

const SCHEMA: &str = include_str!("ledger.sql");
const PAGE: &str = "SELECT artifact, making, page, kind, access, moving, was_public, owner, role, \
                    chosen_by FROM pages WHERE account = ?1";

pub struct SqliteLedger {
    connection: Arc<Mutex<Connection>>,
    changes: watch::Sender<()>,
}

impl SqliteLedger {
    pub fn open(path: &Path) -> Result<Self, OpenError> {
        Ok(Self {
            connection: Arc::new(Mutex::new(open(path, &Schema::new(SCHEMA)?)?)),
            changes: watch::Sender::new(()),
        })
    }

    async fn with<Answer, Work>(&self, work: Work) -> Result<Answer, LedgerUnavailable>
    where
        Answer: Send + 'static,
        Work: FnOnce(&mut Connection) -> rusqlite::Result<Answer> + Send + 'static,
    {
        let connection = self.connection.clone();
        nessa_telemetry::blocking(move || {
            let mut connection = connection.lock().unwrap_or_else(PoisonError::into_inner);
            work(&mut connection)
        })
        .await
        .map_err(|_| LedgerUnavailable)?
        .map_err(|error| {
            tracing::error!(%error, "the record of published pages could not be read or written");
            LedgerUnavailable
        })
    }
}

fn text<Value: Serialize>(value: &Value) -> rusqlite::Result<String> {
    serde_json::to_string(value)
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))
}

fn value<Value: DeserializeOwned>(row: &Row<'_>, column: usize) -> rusqlite::Result<Value> {
    from_text(column, &row.get::<_, String>(column)?)
}

fn from_text<Value: DeserializeOwned>(column: usize, held: &str) -> rusqlite::Result<Value> {
    serde_json::from_str(held).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            column,
            rusqlite::types::Type::Text,
            Box::new(error),
        )
    })
}

fn count(row: &Row<'_>, column: usize) -> rusqlite::Result<Option<u64>> {
    row.get::<_, Option<i64>>(column)?
        .map(|held| {
            u64::try_from(held).map_err(|_| rusqlite::Error::IntegralValueOutOfRange(column, held))
        })
        .transpose()
}

fn saved(count: Option<u64>) -> rusqlite::Result<Option<i64>> {
    count
        .map(|count| {
            i64::try_from(count)
                .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))
        })
        .transpose()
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

fn slot(row: &Row<'_>) -> rusqlite::Result<PageSlot> {
    let KeptAccess(access) = value(row, 4)?;
    if let Some(request) = row.get(1)? {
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
            .get::<_, Option<String>>(5)?
            .map(|held| from_text(5, &held))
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

fn request(row: &Row<'_>) -> rusqlite::Result<RequestRecord> {
    let state: String = row.get(1)?;
    let switch = || {
        Ok::<_, rusqlite::Error>(Switch {
            page: row.get(2)?,
            revision: count(row, 3)?.unwrap_or_default(),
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
        live_before: count(row, 6)?,
        moved: count(row, 7)?,
        again: true,
        account: row.get(8)?,
    })
}

#[async_trait]
impl Ledger for SqliteLedger {
    fn changes(&self) -> watch::Receiver<()> {
        self.changes.subscribe()
    }

    async fn slot(&self, account: &str, artifact: &str) -> Result<PageSlot, LedgerUnavailable> {
        let (account, artifact) = (account.to_owned(), artifact.to_owned());
        self.with(move |held| {
            Ok(held
                .query_row(
                    &format!("{PAGE} AND artifact = ?2"),
                    params![account, artifact],
                    slot,
                )
                .optional()?
                .unwrap_or(PageSlot::Empty))
        })
        .await
    }

    async fn page(
        &self,
        account: &str,
        page_id: &str,
    ) -> Result<Option<PageRecord>, LedgerUnavailable> {
        let (account, page_id) = (account.to_owned(), page_id.to_owned());
        self.with(move |held| {
            Ok(held
                .query_row(
                    &format!("{PAGE} AND page = ?2"),
                    params![account, page_id],
                    slot,
                )
                .optional()?
                .and_then(page))
        })
        .await
    }

    async fn pages(&self, account: &str) -> Result<Vec<PageRecord>, LedgerUnavailable> {
        let account = account.to_owned();
        self.with(move |held| {
            let mut read =
                held.prepare(&format!("{PAGE} AND page IS NOT NULL ORDER BY artifact"))?;
            let found: Vec<PageSlot> = read
                .query_map(params![account], slot)?
                .collect::<rusqlite::Result<_>>()?;
            Ok(found.into_iter().filter_map(page).collect())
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
        self.with(move |held| {
            held.execute(
                "INSERT INTO pages (account, artifact, making, kind, access, was_public, owner, role, chosen_by) \
                 VALUES (?1, ?2, ?3, ?4, ?5, 0, '', '', ?3) \
                 ON CONFLICT (account, artifact) DO UPDATE SET \
                 making = excluded.making, kind = excluded.kind, access = excluded.access \
                 WHERE pages.page IS NULL",
                params![
                    account,
                    artifact,
                    making.request,
                    text(&making.kind)?,
                    text(&KeptAccess(making.access.clone()))?
                ],
            )
            .map(|_| ())
        })
        .await
    }

    async fn forget_making(
        &self,
        account: &str,
        artifact: &str,
        request: &str,
    ) -> Result<(), LedgerUnavailable> {
        let row = [account.to_owned(), artifact.to_owned(), request.to_owned()];
        self.with(move |held| {
            held.execute(
                "DELETE FROM pages WHERE account = ?1 AND artifact = ?2 AND making = ?3",
                row,
            )
            .map(|_| ())
        })
        .await
    }

    async fn save_page(&self, account: &str, record: &PageRecord) -> Result<(), LedgerUnavailable> {
        let (account, record) = (account.to_owned(), record.clone());
        self.with(move |held| {
            held.execute(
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
                    text(&record.kind)?,
                    text(&KeptAccess(access_of(&record)))?,
                    record
                        .moving
                        .as_ref()
                        .map(|moving| text(&(KeptAccess(moving.access.clone()), moving.revision)))
                        .transpose()?,
                    record.was_public,
                    record.owner,
                    text(&record.role)?,
                    record.chosen_by
                ],
            )
            .map(|_| ())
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
        let row = [account.to_owned(), page.to_owned(), artifact.to_owned()];
        self.with(move |held| {
            held.execute(
                "UPDATE pages SET artifact = ?3 WHERE account = ?1 AND page = ?2",
                row,
            )
            .map(|_| ())
        })
        .await?;
        self.changes.send_replace(());
        Ok(())
    }

    async fn forget_page(&self, account: &str, page: &str) -> Result<(), LedgerUnavailable> {
        let row = [account.to_owned(), page.to_owned()];
        self.with(move |held| {
            let work = held.transaction()?;
            work.execute(
                "DELETE FROM releases WHERE account = ?1 AND page = ?2",
                row.clone(),
            )?;
            work.execute("DELETE FROM pages WHERE account = ?1 AND page = ?2", row)?;
            work.commit()
        })
        .await?;
        self.changes.send_replace(());
        Ok(())
    }

    async fn request(&self, asked: &str) -> Result<Option<RequestRecord>, LedgerUnavailable> {
        let asked = asked.to_owned();
        self.with(move |held| {
            held.query_row(
                "SELECT input, state, page, revision, release, version, live_before, moved, \
                 account, from_draft FROM requests WHERE request = ?1",
                params![asked],
                request,
            )
            .optional()
        })
        .await
    }

    async fn claim(&self, asked: &str, record: &RequestRecord) -> Result<bool, LedgerUnavailable> {
        let (asked, record) = (asked.to_owned(), record.clone());
        self.with(move |held| {
            let claimed = held.execute(
                "INSERT INTO requests (request, account, input, state, version, live_before, moved) \
                 VALUES (?1, ?2, ?3, 'new', ?4, ?5, ?6) ON CONFLICT (request) DO NOTHING",
                params![
                    asked,
                    record.account,
                    record.input,
                    record.version,
                    saved(record.live_before)?,
                    saved(record.moved)?
                ],
            )?;
            Ok(claimed == 1)
        })
        .await
    }

    async fn save_request(
        &self,
        asked: &str,
        record: &RequestRecord,
    ) -> Result<(), LedgerUnavailable> {
        let (asked, record) = (asked.to_owned(), record.clone());
        self.with(move |held| {
            let (state, switch) = match &record.state {
                Asked::New => ("new", None),
                Asked::Switching(switch) => ("switching", Some(switch)),
                Asked::Published(switch) => ("published", Some(switch)),
                Asked::Refused => ("refused", None),
            };
            let changed = held.execute(
                "UPDATE requests SET state = ?4, page = ?5, revision = ?6, release = ?7, \
                 version = ?8, live_before = ?9, moved = ?10, from_draft = ?11 \
                 WHERE request = ?1 AND account = ?2 AND input = ?3",
                params![
                    asked,
                    record.account,
                    record.input,
                    state,
                    switch.map(|switch| &switch.page),
                    saved(switch.map(|switch| switch.revision))?,
                    switch.map(|switch| &switch.release),
                    record.version,
                    saved(record.live_before)?,
                    saved(record.moved)?,
                    switch.is_some_and(|switch| switch.from_draft)
                ],
            )?;
            match changed {
                1 => Ok(()),
                changed => Err(rusqlite::Error::StatementChangedRows(changed)),
            }
        })
        .await
    }

    async fn releases(
        &self,
        account: &str,
        page: &str,
    ) -> Result<Vec<ReleaseNote>, LedgerUnavailable> {
        let row = [account.to_owned(), page.to_owned()];
        self.with(move |held| {
            held.prepare(
                "SELECT release, artifact, version, note FROM releases \
                 WHERE account = ?1 AND page = ?2",
            )?
            .query_map(row, |row| {
                Ok(ReleaseNote {
                    release: row.get(0)?,
                    artifact: row.get(1)?,
                    version: row.get(2)?,
                    note: row.get(3)?,
                })
            })?
            .collect()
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
        self.with(move |held| {
            held.execute(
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
            )
            .map(|_| ())
        })
        .await
    }

    async fn next_seen(&self, account: &str) -> Result<u64, LedgerUnavailable> {
        let account = account.to_owned();
        self.with(move |held| {
            held.query_row(
                "INSERT INTO seen (account, count) VALUES (?1, 1) \
                 ON CONFLICT (account) DO UPDATE SET count = count + 1 RETURNING count",
                params![account],
                |row| Ok(count(row, 0)?.unwrap_or_default()),
            )
        })
        .await
    }
}
