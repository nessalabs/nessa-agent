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
use nessa_reminders::{
    Before, By, Cause, ChangeProblem, Decided, Decides, Kept, Owner, Recorded, Reminder,
    ReminderStore, StoreProblem,
};
use nessa_timer::clock;
use tokio::sync::watch;

pub use cedar::CedarReminderPolicy;

const SCHEMA: &str = include_str!("schema.sql");

#[derive(Clone)]
pub struct SqlReminders {
    connection: Arc<Mutex<Connection>>,
    writes: watch::Sender<u64>,
}

fn unavailable(problem: impl Display) -> StoreProblem {
    StoreProblem(problem.to_string())
}

fn stored(number: u64) -> Result<i64, StoreProblem> {
    i64::try_from(number).map_err(unavailable)
}

fn read_back(number: i64) -> Result<u64, StoreProblem> {
    u64::try_from(number).map_err(unavailable)
}

fn now_ms() -> i64 {
    let since = clock::wall_now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| {
        i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
    })
}

fn cause(cause: Cause) -> &'static str {
    match cause {
        Cause::Asked => "asked",
        Cause::Answered => "answered",
        Cause::Deleted => "deleted",
    }
}

impl SqlReminders {
    pub fn open(file: &Path) -> Result<Self, OpenError> {
        let connection = open(file, &Schema::new(SCHEMA)?)?;
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
            writes: watch::Sender::new(0),
        })
    }

    async fn run<T: Send + 'static, E: From<StoreProblem> + Send + 'static>(
        &self,
        work: impl FnOnce(&mut Connection) -> Result<T, E> + Send + 'static,
    ) -> Result<T, E> {
        let connection = self.connection.clone();
        let done = nessa_telemetry::blocking(move || {
            work(&mut connection.lock().unwrap_or_else(PoisonError::into_inner))
        });
        done.await.map_err(unavailable)?
    }
}

fn revision(connection: &Connection, owner: &Owner) -> Result<u64, StoreProblem> {
    let found: Option<i64> = connection
        .query_row(
            "SELECT revision FROM lists WHERE organization = ?1 AND person = ?2",
            params![owner.organization, owner.person],
            |row| row.get(0),
        )
        .optional()
        .map_err(unavailable)?;
    read_back(found.unwrap_or(0))
}

fn reminder((until, set_at): (Option<i64>, i64)) -> Result<Reminder, StoreProblem> {
    Ok(Reminder {
        until_ms: until.map(read_back).transpose()?,
        set_at: read_back(set_at)?,
    })
}

fn kept(connection: &mut Connection, owner: &Owner) -> Result<Kept, StoreProblem> {
    let connection = connection.transaction().map_err(unavailable)?;
    let mut rows = connection
        .prepare_cached(
            "SELECT chat, until_ms, set_at FROM reminders
             WHERE organization = ?1 AND person = ?2 ORDER BY set_at",
        )
        .map_err(unavailable)?;
    let rows = rows
        .query_map(params![owner.organization, owner.person], |row| {
            Ok((row.get(0)?, (row.get(1)?, row.get(2)?)))
        })
        .map_err(unavailable)?;
    let mut reminders = Vec::new();
    for row in rows {
        let (chat, kept) = row.map_err(unavailable)?;
        reminders.push((chat, reminder(kept)?));
    }
    Ok(Kept {
        revision: revision(&connection, owner)?,
        reminders,
    })
}

fn before(connection: &Connection, owner: &Owner, chat: &str) -> Result<Before, StoreProblem> {
    let count: i64 = connection
        .query_row(
            "SELECT count(*) FROM reminders WHERE organization = ?1 AND person = ?2",
            params![owner.organization, owner.person],
            |row| row.get(0),
        )
        .map_err(unavailable)?;
    let there = connection
        .query_row(
            "SELECT until_ms, set_at FROM reminders
             WHERE organization = ?1 AND person = ?2 AND chat = ?3",
            params![owner.organization, owner.person, chat],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(unavailable)?;
    Ok(Before {
        revision: revision(connection, owner)?,
        kept: usize::try_from(count).map_err(unavailable)?,
        reminder: there.map(reminder).transpose()?,
    })
}

fn recorded(
    connection: &Connection,
    owner: &Owner,
    by: &By,
) -> Result<Option<Recorded>, StoreProblem> {
    let found: Option<(String, i64)> = connection
        .query_row(
            "SELECT asked, revision FROM changes
             WHERE organization = ?1 AND person = ?2 AND who = ?3 AND cause = ?4 AND request = ?5",
            params![
                owner.organization,
                owner.person,
                by.who,
                cause(by.cause),
                by.request
            ],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(unavailable)?;
    let recorded = found.map(|(asked, revision)| {
        let revision = read_back(revision)?;
        Ok(Recorded { asked, revision })
    });
    recorded.transpose()
}

fn write(
    transaction: &Transaction<'_>,
    owner: &Owner,
    chat: &str,
    revision: i64,
    now: Option<Reminder>,
) -> Result<(), StoreProblem> {
    let (organization, person) = (&owner.organization, &owner.person);
    transaction
        .execute(
            "INSERT INTO lists (organization, person, revision) VALUES (?1, ?2, ?3)
             ON CONFLICT (organization, person) DO UPDATE SET revision = excluded.revision",
            params![organization, person, revision],
        )
        .map_err(unavailable)?;
    let written = match now {
        Some(now) => transaction.execute(
            "INSERT INTO reminders (organization, person, chat, until_ms, set_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (organization, person, chat)
             DO UPDATE SET until_ms = excluded.until_ms, set_at = excluded.set_at",
            params![
                organization,
                person,
                chat,
                now.until_ms.map(stored).transpose()?,
                stored(now.set_at)?
            ],
        ),
        None => transaction.execute(
            "DELETE FROM reminders WHERE organization = ?1 AND person = ?2 AND chat = ?3",
            params![organization, person, chat],
        ),
    };
    written.map_err(unavailable)?;
    Ok(())
}

fn change(
    connection: &mut Connection,
    owner: &Owner,
    chat: &str,
    by: &By,
    decides: Decides,
) -> Result<(u64, bool), ChangeProblem> {
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(unavailable)?;
    let before = before(&transaction, owner, chat)?;
    let already = recorded(&transaction, owner, by)?;
    let (record, now) = match decides(before, already)? {
        Decided::Already(record) => return Ok((record.revision, false)),
        Decided::Nothing { revision } => return Ok((revision, false)),
        Decided::Record { record, now } => (record, now),
    };
    let revision = stored(record.revision)?;
    let moved = record.revision != before.revision;
    if moved {
        write(&transaction, owner, chat, revision, now)?;
    }
    let was_until = before.reminder.and_then(|there| there.until_ms);
    transaction
        .execute(
            "INSERT INTO changes
             (organization, person, who, cause, request, asked, revision, chat,
              was_kept, was_until_ms, at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                owner.organization,
                owner.person,
                by.who,
                cause(by.cause),
                by.request,
                record.asked,
                revision,
                chat,
                before.reminder.is_some(),
                was_until.map(stored).transpose()?,
                now_ms(),
            ],
        )
        .map_err(unavailable)?;
    transaction.commit().map_err(unavailable)?;
    Ok((record.revision, moved))
}

#[async_trait]
impl ReminderStore for SqlReminders {
    fn changes(&self) -> watch::Receiver<u64> {
        self.writes.subscribe()
    }

    async fn read(&self, owner: &Owner) -> Result<Kept, StoreProblem> {
        let owner = owner.clone();
        self.run(move |connection| kept(connection, &owner)).await
    }

    async fn whose(&self, chat: &str) -> Result<Vec<Owner>, StoreProblem> {
        let chat = chat.to_owned();
        self.run(move |connection| {
            let mut rows = connection
                .prepare_cached("SELECT organization, person FROM reminders WHERE chat = ?1")
                .map_err(unavailable)?;
            let people = rows
                .query_map(params![chat], |row| {
                    Ok(Owner {
                        organization: row.get(0)?,
                        person: row.get(1)?,
                    })
                })
                .map_err(unavailable)?;
            people.collect::<Result<_, _>>().map_err(unavailable)
        })
        .await
    }

    async fn chats(&self) -> Result<Vec<String>, StoreProblem> {
        self.run(|connection| {
            let mut rows = connection
                .prepare_cached("SELECT DISTINCT chat FROM reminders")
                .map_err(unavailable)?;
            let chats = rows.query_map([], |row| row.get(0)).map_err(unavailable)?;
            chats.collect::<Result<_, _>>().map_err(unavailable)
        })
        .await
    }

    async fn change(
        &self,
        owner: &Owner,
        chat: &str,
        by: &By,
        decides: Decides,
    ) -> Result<u64, ChangeProblem> {
        let (owner, chat, by) = (owner.clone(), chat.to_owned(), by.clone());
        let writes = self.writes.clone();
        self.run(move |connection| {
            let (revision, moved) = change(connection, &owner, &chat, &by, decides)?;
            if moved {
                writes.send_modify(|count| *count = count.wrapping_add(1));
            }
            Ok(revision)
        })
        .await
    }
}
