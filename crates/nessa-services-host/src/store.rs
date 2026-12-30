use std::{
    fmt::Display,
    path::Path,
    sync::{Arc, Mutex, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};

use async_trait::async_trait;
use nessa_conversation_core::ConversationId;
use nessa_data::local::{
    open,
    rusqlite::{params, Connection, Transaction, TransactionBehavior},
    OpenError, Schema,
};
use nessa_services::{
    application::{Saved, ServiceStore, StoreProblem},
    domain::{
        Actor, Entry, Port, Run, Service, ServiceCommand, ServiceId, ServiceName, State, What,
    },
};
use serde_json::{json, Value};

const SCHEMA: &str = include_str!("schema.sql");

#[derive(Clone)]
pub struct SqlServices {
    connection: Arc<Mutex<Connection>>,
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
            "INSERT INTO journal (chat, name, run, by, what, at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                entry.chat.to_string(),
                entry.name.as_str(),
                entry.run,
                by(&entry.by).to_string(),
                what(&entry.what).to_string(),
                at_ms(entry.at),
            ],
        )
        .map_err(unavailable)?;
    Ok(())
}

fn put(transaction: &Transaction<'_>, service: &Service) -> Result<(), StoreProblem> {
    let (word, left_over) = word(service.run.state());
    let folder = service.folder.to_str().ok_or_else(damaged)?;
    transaction
        .execute(
            "INSERT INTO services (id, chat, name, command, folder, port, run, state, left_over)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT (id) DO UPDATE SET
                 command = excluded.command, folder = excluded.folder, port = excluded.port,
                 run = excluded.run, state = excluded.state, left_over = excluded.left_over",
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
    })
}

fn read(connection: &Connection, only: Option<&ServiceId>) -> Result<Vec<Service>, StoreProblem> {
    let mut asked = connection
        .prepare(
            "SELECT id, chat, name, command, folder, port, run, state, left_over FROM services
             WHERE ?1 IS NULL OR id = ?1",
        )
        .map_err(unavailable)?;
    let rows = asked
        .query_map(params![only.map(ServiceId::as_str)], |row| {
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
            })
        })
        .map_err(unavailable)?;
    rows.map(|row| service(row.map_err(unavailable)?).ok_or_else(damaged))
        .collect()
}

impl SqlServices {
    pub fn open(file: &Path) -> Result<Self, OpenError> {
        let connection = open(file, &Schema::new(SCHEMA)?)?;
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
        })
    }

    async fn with<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut Connection) -> Result<T, StoreProblem> + Send + 'static,
    ) -> Result<T, StoreProblem> {
        let connection = self.connection.clone();
        nessa_telemetry::blocking(move || {
            work(&mut connection.lock().unwrap_or_else(PoisonError::into_inner))
        })
        .await
        .map_err(unavailable)?
    }

    async fn write<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Transaction<'_>) -> Result<T, StoreProblem> + Send + 'static,
    ) -> Result<T, StoreProblem> {
        self.with(move |connection| {
            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(unavailable)?;
            let done = work(&transaction)?;
            transaction.commit().map_err(unavailable)?;
            Ok(done)
        })
        .await
    }

    async fn write_if_seen(
        &self,
        seen: Option<Run>,
        service: ServiceId,
        entries: Vec<Entry>,
        work: impl FnOnce(&Transaction<'_>) -> Result<(), StoreProblem> + Send + 'static,
    ) -> Result<Saved, StoreProblem> {
        self.write(move |transaction| {
            let row = read(transaction, Some(&service))?.into_iter().next();
            if row.as_ref().map(|row| row.run) != seen {
                return Ok(Saved::Overtaken(row));
            }
            work(transaction)?;
            for entry in &entries {
                write_down(transaction, entry)?;
            }
            Ok(Saved::Now)
        })
        .await
    }
}

#[async_trait]
impl ServiceStore for SqlServices {
    async fn all(&self) -> Result<Vec<Service>, StoreProblem> {
        self.with(|connection| read(connection, None)).await
    }

    async fn one(&self, service: &ServiceId) -> Result<Option<Service>, StoreProblem> {
        let id = service.clone();
        self.with(move |connection| read(connection, Some(&id)))
            .await
            .map(|found| found.into_iter().next())
    }

    async fn put(
        &self,
        seen: Option<Run>,
        service: &Service,
        entries: Vec<Entry>,
    ) -> Result<Saved, StoreProblem> {
        let kept = service.clone();
        self.write_if_seen(seen, service.id.clone(), entries, move |transaction| {
            put(transaction, &kept)
        })
        .await
    }

    async fn remove(
        &self,
        seen: Run,
        service: &ServiceId,
        entries: Vec<Entry>,
    ) -> Result<Saved, StoreProblem> {
        let id = service.clone();
        self.write_if_seen(Some(seen), service.clone(), entries, move |transaction| {
            let gone =
                transaction.execute("DELETE FROM services WHERE id = ?1", params![id.as_str()]);
            gone.map(drop).map_err(unavailable)
        })
        .await
    }

    async fn note(&self, entry: Entry) -> Result<(), StoreProblem> {
        self.write(move |transaction| write_down(transaction, &entry))
            .await
    }
}
