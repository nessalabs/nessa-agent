use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth_ports::application::ports::Clock;
use nessa_databases_talk::{Database, Engine};
use nessa_local_storage::{create_directory, sync_directory, PrivateTempFile};
use nessa_telemetry::{Fact, Run};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::reading::{About, Entry, NotKept, Progress, Record, Who};

#[derive(Clone)]
pub struct RecordFiles {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}

impl RecordFiles {
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Self {
        Self { directory, clock }
    }

    fn write(&self, entry: &Entry) -> std::io::Result<()> {
        let at = self.clock.unix_milliseconds();
        let id = format!("database-read-{at:013}-{}", Uuid::new_v4());
        let (progress, fact, why) = match entry.progress {
            Progress::Asked => ("asked", "databases.read_requested", None),
            Progress::Done => ("done", "databases.read", None),
            Progress::Refused(why) => ("refused", "databases.read_refused", Some(why)),
        };
        let (cause, initiator) = match &entry.who {
            Who::Person {
                principal,
                credential,
            } => (
                "caller_requested",
                json!({ "kind": "principal", "principalId": principal, "credentialId": credential }),
            ),
            Who::Agent { turn } => (
                "agent_tool_called",
                json!({ "kind": "agent", "sessionId": entry.chat.to_string(), "turnId": turn }),
            ),
        };
        let about = match &entry.about {
            About::Tables => json!({ "kind": "tables" }),
            About::Table { schema, name } => {
                json!({ "kind": "table", "schema": schema, "table": name })
            }
            About::Sql => json!({ "kind": "sql" }),
        };
        let value = json!({
            "recordId": id,
            "requestId": entry.request,
            "observedAtMs": at,
            "kind": "database_read",
            "progress": progress,
            "refusal": why,
            "sessionId": entry.chat.to_string(),
            "database": entry.database.as_ref().map(on_record),
            "about": about,
            "cause": cause,
            "initiator": initiator,
        });
        create_directory(&self.directory)?;
        let mut file = PrivateTempFile::new_in(&self.directory)?;
        serde_json::to_writer(file.as_file_mut(), &value)?;
        file.as_file_mut().write_all(b"\n")?;
        file.as_file().sync_all()?;
        file.publish(&self.directory.join(format!("{id}.json")))?;
        sync_directory(&self.directory)?;
        let fact = Fact::new(fact);
        Run::here().raise(match why {
            Some(why) => fact.word("refusal", why),
            None => fact,
        });
        Ok(())
    }
}

fn on_record(database: &Database) -> Value {
    let Database {
        source,
        engine,
        name,
        host,
        port,
        is_here,
    } = database;
    let engine = match engine {
        Engine::Postgres => "postgres",
        Engine::Sqlite => "sqlite",
    };
    json!({
        "source": source, "engine": engine, "name": name,
        "host": host, "port": port, "isHere": is_here,
    })
}

#[async_trait]
impl Record for RecordFiles {
    async fn keep(&self, entry: &Entry) -> Result<(), NotKept> {
        let (files, entry) = (self.clone(), entry.clone());
        let kept = nessa_telemetry::blocking(move || files.write(&entry)).await;
        match kept {
            Ok(Ok(())) => Ok(()),
            _ => Err(NotKept),
        }
    }
}
