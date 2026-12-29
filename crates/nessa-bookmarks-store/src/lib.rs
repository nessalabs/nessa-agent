#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod cedar;

use std::{
    fmt::Display,
    path::Path,
    sync::{Arc, Mutex, PoisonError},
    time::UNIX_EPOCH,
};

use async_trait::async_trait;
use nessa_data::local::{
    open,
    rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior},
    OpenError, Schema,
};
use nessa_timer::clock;
use tokio::sync::watch;

use nessa_bookmarks::application::{
    BookmarkStore, By, ChangeProblem, Decided, Decides, Kept, Recorded, StoreProblem,
};
use nessa_bookmarks::domain::{Bookmarks, Item, ItemId, Node, Owner, LIMITS};

pub use cedar::CedarBookmarkPolicy;

const SCHEMA: &str = include_str!("schema.sql");

#[derive(Clone)]
pub struct SqlBookmarks {
    connection: Arc<Mutex<Connection>>,
    writes: watch::Sender<u64>,
}

fn unavailable(problem: impl Display) -> StoreProblem {
    StoreProblem(problem.to_string())
}

fn damaged() -> StoreProblem {
    StoreProblem("the kept bookmarks can't be read".into())
}

fn now_ms() -> i64 {
    let since = clock::wall_now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| {
        i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
    })
}

impl SqlBookmarks {
    pub fn open(file: &Path) -> Result<Self, OpenError> {
        let connection = open(file, &Schema::new(SCHEMA)?)?;
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
            writes: watch::Sender::new(0),
        })
    }
}

fn kept(connection: &Connection, owner: &Owner) -> Result<Kept, StoreProblem> {
    let whose = params![owner.organization, owner.person];
    let revision: Option<i64> = connection
        .query_row(
            "SELECT revision FROM lists WHERE organization = ?1 AND person = ?2",
            whose,
            |row| row.get(0),
        )
        .optional()
        .map_err(unavailable)?;
    let Some(revision) = revision else {
        return Ok(Kept::default());
    };
    let mut rows = connection
        .prepare_cached(
            "SELECT id, folder, name, url FROM items
             WHERE organization = ?1 AND person = ?2 ORDER BY place",
        )
        .map_err(unavailable)?;
    let rows = rows
        .query_map(whose, |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })
        .map_err(unavailable)?;
    let mut nodes = Vec::new();
    for row in rows {
        nodes.push(node(row.map_err(unavailable)?).ok_or_else(damaged)?);
    }
    let bookmarks = Bookmarks::read(nodes, &LIMITS).map_err(|_| damaged())?;
    Ok(Kept {
        revision: u64::try_from(revision).map_err(unavailable)?,
        bookmarks,
    })
}

type Row = (String, Option<String>, String, Option<String>);

fn node((id, folder, name, url): Row) -> Option<Node<ItemId, Item>> {
    let what = match url {
        Some(url) => Item::page(&name, &url),
        None => Item::folder(&name),
    };
    Some(Node {
        id: ItemId::new(id)?,
        folder: match folder {
            Some(folder) => Some(ItemId::new(folder)?),
            None => None,
        },
        what: what.ok()?,
    })
}

fn recorded(
    connection: &Connection,
    owner: &Owner,
    by: &By,
) -> Result<Option<Recorded>, StoreProblem> {
    let found: Option<(String, i64, String)> = connection
        .query_row(
            "SELECT asked, revision, held FROM changes
             WHERE organization = ?1 AND person = ?2 AND who = ?3 AND request = ?4",
            params![owner.organization, owner.person, by.who, by.request],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()
        .map_err(unavailable)?;
    let Some((asked, revision, held)) = found else {
        return Ok(None);
    };
    let held: Vec<(String, String)> = serde_json::from_str(&held).map_err(unavailable)?;
    let pairs = held.into_iter().map(|(asked, there)| {
        let pair = (ItemId::new(asked)?, ItemId::new(there)?);
        Some(pair)
    });
    Ok(Some(Recorded {
        asked,
        revision: u64::try_from(revision).map_err(unavailable)?,
        held: pairs.collect::<Option<_>>().ok_or_else(damaged)?,
    }))
}

fn write(
    transaction: &Transaction<'_>,
    owner: &Owner,
    revision: i64,
    bookmarks: &Bookmarks,
) -> Result<(), StoreProblem> {
    let whose = params![owner.organization, owner.person];
    transaction
        .execute(
            "INSERT INTO lists (organization, person, revision) VALUES (?1, ?2, ?3)
             ON CONFLICT (organization, person) DO UPDATE SET revision = excluded.revision",
            params![owner.organization, owner.person, revision],
        )
        .map_err(unavailable)?;
    transaction
        .execute(
            "DELETE FROM items WHERE organization = ?1 AND person = ?2",
            whose,
        )
        .map_err(unavailable)?;
    let mut insert = transaction
        .prepare_cached(
            "INSERT INTO items (organization, person, place, id, folder, name, url)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )
        .map_err(unavailable)?;
    for (place, node) in bookmarks.nodes().iter().enumerate() {
        insert
            .execute(params![
                owner.organization,
                owner.person,
                i64::try_from(place).map_err(unavailable)?,
                node.id.as_str(),
                node.folder.as_ref().map(ItemId::as_str),
                node.what.name(),
                node.what.url(),
            ])
            .map_err(unavailable)?;
    }
    Ok(())
}

fn change(
    connection: &mut Connection,
    owner: &Owner,
    by: &By,
    decides: Decides,
) -> Result<Recorded, ChangeProblem> {
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(unavailable)?;
    let before = kept(&transaction, owner)?;
    let already = recorded(&transaction, owner, by)?;
    let (bookmarks, record, journal) = match decides(&before, already)? {
        Decided::Already(record) => return Ok(record),
        Decided::Keep {
            bookmarks,
            record,
            journal,
        } => (bookmarks, record, journal),
    };
    let revision = i64::try_from(record.revision).map_err(unavailable)?;
    let pairs = record.held.iter();
    let held: Vec<_> = pairs
        .map(|(asked, there)| (asked.as_str(), there.as_str()))
        .collect();
    if record.revision != before.revision {
        write(&transaction, owner, revision, &bookmarks)?;
    }
    transaction
        .execute(
            "INSERT INTO changes
             (organization, person, request, asked, revision, held, who, chat, turn, at_ms, steps)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                owner.organization,
                owner.person,
                by.request,
                record.asked,
                revision,
                serde_json::to_string(&held).map_err(unavailable)?,
                by.who,
                by.agent.as_ref().map(|agent| &agent.chat),
                by.agent.as_ref().map(|agent| &agent.turn),
                now_ms(),
                journal,
            ],
        )
        .map_err(unavailable)?;
    transaction.commit().map_err(unavailable)?;
    Ok(record)
}

#[async_trait]
impl BookmarkStore for SqlBookmarks {
    fn changes(&self) -> watch::Receiver<u64> {
        self.writes.subscribe()
    }

    async fn read(&self, owner: &Owner) -> Result<Kept, StoreProblem> {
        let (connection, owner) = (self.connection.clone(), owner.clone());
        let read = nessa_telemetry::blocking(move || {
            kept(
                &connection.lock().unwrap_or_else(PoisonError::into_inner),
                &owner,
            )
        });
        read.await.map_err(unavailable)?
    }

    async fn change(
        &self,
        owner: &Owner,
        by: &By,
        decides: Decides,
    ) -> Result<Recorded, ChangeProblem> {
        let (connection, owner, by) = (self.connection.clone(), owner.clone(), by.clone());
        let writes = self.writes.clone();
        let changed = nessa_telemetry::blocking(move || {
            let mut connection = connection.lock().unwrap_or_else(PoisonError::into_inner);
            let changed = change(&mut connection, &owner, &by, decides)?;
            writes.send_modify(|count| *count = count.wrapping_add(1));
            Ok(changed)
        });
        changed.await.map_err(unavailable)?
    }
}
