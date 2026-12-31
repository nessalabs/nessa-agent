use std::{
    fmt::Display,
    fs::{File, TryLockError},
    path::Path,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use async_trait::async_trait;
use nessa_conversation_core::ConversationId;
use nessa_data::local::{
    open,
    rusqlite::{params, Connection, Transaction, TransactionBehavior},
    Schema, Upgrade,
};
use nessa_local_storage::OpenMode;
use nessa_services::{
    application::{ServiceStore, StoreProblem},
    domain::{
        Actor, Entry, Port, Run, Service, ServiceCommand, ServiceId, ServiceName, State, What,
    },
};
use nessa_timer::clock;
use serde_json::{json, Value};

const SCHEMA: &str = include_str!("schema.sql");

const UPGRADES: &[Upgrade] = &[
    Upgrade::new(1, include_str!("schema_1_to_2.sql")),
    Upgrade::new(2, include_str!("schema_2_to_3.sql")),
];

const LOOK_AGAIN: Duration = Duration::from_millis(50);

struct Open {
    connection: Mutex<Connection>,
    _alone: File,
}

#[derive(Clone)]
pub struct SqlServices {
    open: Arc<Open>,
}

async fn alone(file: &Path, longest: Duration) -> Result<File, StoreProblem> {
    let lock = file.with_extension("lock");
    let lock = nessa_local_storage::open(&lock, OpenMode::OpenOrCreate).map_err(unavailable)?;
    let taken = async {
        loop {
            match lock.try_lock() {
                Ok(()) => return Ok(()),
                Err(TryLockError::WouldBlock) => clock::sleep(LOOK_AGAIN).await,
                Err(TryLockError::Error(error)) => return Err(unavailable(error)),
            }
        }
    };
    let held = || StoreProblem("another gateway still keeps the services".into());
    clock::timeout(longest, taken).await.map_err(|_| held())??;
    Ok(lock)
}

fn unavailable(problem: impl Display) -> StoreProblem {
    StoreProblem(problem.to_string())
}

fn damaged() -> StoreProblem {
    StoreProblem("a kept service can't be read".into())
}

fn at_ms(at: SystemTime) -> i64 {
    let since = at.duration_since(UNIX_EPOCH);
    since.map_or(0, |since| {
        i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
    })
}

fn word(state: State) -> (&'static str, bool) {
    match state {
        State::Starting => ("starting", false),
        State::Running => ("running", false),
        State::Answering => ("answering", false),
        State::Stopping => ("stopping", false),
        State::StillRunning => ("stillRunning", false),
        State::Stopped { left_over } => ("stopped", left_over),
        State::Ended { left_over } => ("ended", left_over),
        State::Failed => ("failed", false),
    }
}

fn state(word: &str, left_over: bool) -> Option<State> {
    Some(match word {
        "starting" => State::Starting,
        "running" => State::Running,
        "answering" => State::Answering,
        "stopping" => State::Stopping,
        "stillRunning" => State::StillRunning,
        "stopped" => State::Stopped { left_over },
        "ended" => State::Ended { left_over },
        "failed" => State::Failed,
        _ => return None,
    })
}

fn told(state: State) -> Value {
    let (word, left_over) = word(state);
    json!({ "state": word, "leftOver": left_over })
}

fn by(actor: &Actor) -> Value {
    match actor {
        Actor::Agent { turn } => json!({ "kind": "agent", "turn": turn }),
        Actor::Person {
            principal,
            credential,
        } => json!({ "kind": "person", "principal": principal, "credential": credential }),
        Actor::ChatDeleted => json!({ "kind": "chatDeleted" }),
        Actor::ChatLeft => json!({ "kind": "chatLeft" }),
        Actor::Itself => json!({ "kind": "itself" }),
        Actor::GatewayCameBack => json!({ "kind": "gatewayCameBack" }),
    }
}

fn what(what: &What) -> Value {
    match what {
        What::StartAsked => json!({ "kind": "startAsked" }),
        What::StopAsked => json!({ "kind": "stopAsked" }),
        What::Came { from, to } => {
            json!({ "kind": "came", "from": told(*from), "to": told(*to) })
        }
        What::Refused { why } => json!({ "kind": "refused", "why": why }),
        What::Removed => json!({ "kind": "removed" }),
    }
}

fn write_down(transaction: &Transaction<'_>, entry: &Entry) -> Result<(), StoreProblem> {
    transaction
        .execute(
            "INSERT INTO journal (chat, name, run, by, what, at_ms, service)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                entry.chat.to_string(),
                entry.name.as_str(),
                entry.run,
                by(&entry.by).to_string(),
                what(&entry.what).to_string(),
                at_ms(entry.at),
                entry.service.as_ref().map(ServiceId::as_str),
            ],
        )
        .map_err(unavailable)?;
    Ok(())
}

fn write_all(transaction: &Transaction<'_>, entries: &[Entry]) -> Result<(), StoreProblem> {
    entries
        .iter()
        .try_for_each(|entry| write_down(transaction, entry))
}

fn put(transaction: &Transaction<'_>, service: &Service) -> Result<(), StoreProblem> {
    let (word, left_over) = word(service.run.state());
    let folder = service.folder.to_str().ok_or_else(damaged)?;
    transaction
        .execute(
            "INSERT INTO services
                 (id, chat, name, command, folder, port, run, state, left_over, started_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT (id) DO UPDATE SET
                 command = excluded.command, folder = excluded.folder, port = excluded.port,
                 run = excluded.run, state = excluded.state, left_over = excluded.left_over,
                 started_at_ms = excluded.started_at_ms",
            params![
                service.id.as_str(),
                service.chat.to_string(),
                service.name.as_str(),
                service.command.text(),
                folder,
                service.port.map(Port::number),
                service.run.number(),
                word,
                left_over,
                at_ms(service.started_at),
            ],
        )
        .map_err(unavailable)?;
    Ok(())
}

struct Row {
    id: String,
    chat: String,
    name: String,
    command: String,
    folder: String,
    port: Option<u16>,
    run: u32,
    state: String,
    left_over: bool,
    started_at_ms: i64,
}

fn service(row: Row) -> Option<Service> {
    Some(Service {
        id: ServiceId::read(&row.id).ok()?,
        chat: ConversationId::new(&row.chat).ok()?,
        name: ServiceName::new(&row.name).ok()?,
        command: ServiceCommand::new(&row.command).ok()?,
        folder: row.folder.into(),
        port: row.port.map(Port::new).transpose().ok()?,
        run: Run::saved(row.run, state(&row.state, row.left_over)?),
        started_at: UNIX_EPOCH + Duration::from_millis(row.started_at_ms.try_into().ok()?),
    })
}

fn all(connection: &Connection) -> Result<Vec<Service>, StoreProblem> {
    let mut read = connection
        .prepare(
            "SELECT id, chat, name, command, folder, port, run, state, left_over, started_at_ms
             FROM services",
        )
        .map_err(unavailable)?;
    let rows = read
        .query_map([], |row| {
            Ok(Row {
                id: row.get(0)?,
                chat: row.get(1)?,
                name: row.get(2)?,
                command: row.get(3)?,
                folder: row.get(4)?,
                port: row.get(5)?,
                run: row.get(6)?,
                state: row.get(7)?,
                left_over: row.get(8)?,
                started_at_ms: row.get(9)?,
            })
        })
        .map_err(unavailable)?;
    rows.map(|row| service(row.map_err(unavailable)?).ok_or_else(damaged))
        .collect()
}

impl SqlServices {
    pub async fn open(file: &Path, longest_wait: Duration) -> Result<Self, StoreProblem> {
        let alone = alone(file, longest_wait).await?;
        let schema = Schema::new(SCHEMA)
            .and_then(|schema| schema.with_upgrades(UPGRADES))
            .map_err(unavailable)?;
        let connection = open(file, &schema).map_err(unavailable)?;
        Ok(Self {
            open: Arc::new(Open {
                connection: Mutex::new(connection),
                _alone: alone,
            }),
        })
    }

    async fn with<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut Connection) -> Result<T, StoreProblem> + Send + 'static,
    ) -> Result<T, StoreProblem> {
        let open = self.open.clone();
        nessa_telemetry::blocking(move || {
            work(
                &mut open
                    .connection
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner),
            )
        })
        .await
        .map_err(unavailable)?
    }

    async fn write(
        &self,
        work: impl FnOnce(&Transaction<'_>) -> Result<(), StoreProblem> + Send + 'static,
    ) -> Result<(), StoreProblem> {
        self.with(move |connection| {
            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(unavailable)?;
            work(&transaction)?;
            transaction.commit().map_err(unavailable)
        })
        .await
    }
}

#[async_trait]
impl ServiceStore for SqlServices {
    async fn all(&self) -> Result<Vec<Service>, StoreProblem> {
        self.with(|connection| all(connection)).await
    }

    async fn put(&self, service: &Service, entries: Vec<Entry>) -> Result<(), StoreProblem> {
        let service = service.clone();
        self.write(move |transaction| {
            put(transaction, &service)?;
            write_all(transaction, &entries)
        })
        .await
    }

    async fn remove(&self, service: &ServiceId, entries: Vec<Entry>) -> Result<(), StoreProblem> {
        let service = service.clone();
        self.write(move |transaction| {
            transaction
                .execute(
                    "DELETE FROM services WHERE id = ?1",
                    params![service.as_str()],
                )
                .map_err(unavailable)?;
            write_all(transaction, &entries)
        })
        .await
    }

    async fn note(&self, entry: Entry) -> Result<(), StoreProblem> {
        self.write(move |transaction| write_down(transaction, &entry))
            .await
    }
}
