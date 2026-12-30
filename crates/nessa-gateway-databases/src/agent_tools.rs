use std::path::PathBuf;

use nessa_databases_talk::{Asked, Column, Database, Engine, Field, Refusal, Rows, TableName};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::reading::{Asking, NotRead, Reading, Stop, Until};

const LIST: &str = "list_databases";
const TABLES: &str = "list_tables";
const ROWS: &str = "read_rows";
const MOST_SQL: usize = 16 * 1024;
const UNREADABLE: &str = "The arguments could not be read. read_rows takes either a table or sql.";
const UNAVAILABLE: &str = "Databases are unavailable for this call.";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NoInput {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TablesInput {
    database: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RowsInput {
    database: Option<String>,
    table: Option<String>,
    schema: Option<String>,
    sql: Option<String>,
    #[serde(default)]
    from: usize,
}

#[derive(Debug, PartialEq)]
enum What {
    List,
    Tables(Option<String>),
    Rows(Option<String>, Asked, usize),
}

#[derive(Debug, PartialEq)]
pub struct AgentAsk(What);

pub struct AgentTurn {
    pub asking: Asking,
    pub folder: Option<PathBuf>,
    pub stop: Stop,
}

impl AgentAsk {
    pub fn read(tool: &str, arguments: Value) -> Result<Self, String> {
        let unreadable = |_| UNREADABLE.to_owned();
        let what = match tool {
            LIST => {
                let NoInput {} = serde_json::from_value(arguments).map_err(unreadable)?;
                What::List
            }
            TABLES => {
                let input: TablesInput = serde_json::from_value(arguments).map_err(unreadable)?;
                What::Tables(input.database)
            }
            ROWS => {
                let input: RowsInput = serde_json::from_value(arguments).map_err(unreadable)?;
                let asked = match (input.table, input.sql) {
                    (Some(table), None) => Asked::Table {
                        schema: input.schema,
                        table,
                        filters: Vec::new(),
                        order: None,
                    },
                    (None, Some(sql)) if input.schema.is_none() && input.from == 0 => {
                        Asked::Sql { sql }
                    }
                    _ => return Err(UNREADABLE.into()),
                };
                What::Rows(input.database, asked, input.from)
            }
            _ => return Err(UNREADABLE.into()),
        };
        Ok(Self(what))
    }

    pub async fn done(self, reading: &Reading, turn: AgentTurn) -> Result<Value, String> {
        let AgentTurn {
            asking,
            folder,
            stop,
        } = turn;
        let folder = folder.ok_or_else(|| said(&NotRead::ChatIsElsewhere))?;
        let found = reading.find(&folder, stop.clone()).await;
        let found = found.map_err(|why| said(&why))?;
        let until = Until::Stopped(stop);
        match self.0 {
            What::List => {
                let databases: Vec<_> = found.databases.iter().map(told).collect();
                Ok(json!({ "databases": databases, "hasMore": found.has_more }))
            }
            What::Tables(source) => {
                let database = the_one(found.databases, source.as_deref())?;
                let about = told(&database);
                let read = reading.tables(asking, Ok(&folder), database, until).await;
                let read = read.map_err(|why| said(&why))?;
                let tables: Vec<_> = read.tables.iter().map(named).collect();
                Ok(json!({ "database": about, "tables": tables, "hasMore": read.has_more }))
            }
            What::Rows(source, asked, from) => {
                let database = the_one(found.databases, source.as_deref())?;
                let about = told(&database);
                let read = reading
                    .rows(asking, Ok(&folder), database, (asked, from), until)
                    .await;
                let read = read.map_err(|why| said(&why))?;
                Ok(rows(about, read, from))
            }
        }
    }
}

fn the_one(found: Vec<Database>, source: Option<&str>) -> Result<Database, String> {
    let sources = || {
        let here: Vec<_> = found
            .iter()
            .filter(|one| one.is_here)
            .map(|one| one.source.as_str())
            .collect();
        here.join(", ")
    };
    let mut fits = found
        .iter()
        .filter(|one| source.map_or(one.is_here, |source| one.source == source));
    match (fits.next(), fits.next()) {
        (Some(one), None) => Ok(one.clone()),
        (Some(_), Some(_)) => Err(format!("Name one of the databases: {}.", sources())),
        (None, _) if source.is_some() && !sources().is_empty() => Err(format!(
            "This project has no such database. It has: {}.",
            sources()
        )),
        (None, _) => Err("This project names no database on this computer in its .env files, and has no SQLite file.".into()),
    }
}

fn told(database: &Database) -> Value {
    let mut told = json!({
        "database": database.source,
        "engine": match database.engine {
            Engine::Postgres => "postgres",
            Engine::Sqlite => "sqlite",
        },
        "name": database.name,
        "onThisComputer": database.is_here,
    });
    if let Some(host) = &database.host {
        told["host"] = json!(host);
    }
    if let Some(port) = database.port {
        told["port"] = json!(port);
    }
    told
}

fn named(TableName { schema, name }: &TableName) -> Value {
    match schema {
        Some(schema) => json!({ "schema": schema, "table": name }),
        None => json!({ "table": name }),
    }
}

fn described(column: &Column) -> Value {
    let mut described = json!({ "name": column.name });
    if let Some(kind) = &column.kind {
        described["kind"] = json!(kind);
    }
    if column.is_key {
        described["isKey"] = json!(true);
    }
    if let Some(to) = &column.points_to {
        described["pointsTo"] = json!(format!("{}.{}", to.table, to.column));
    }
    described
}

fn rows(about: Value, read: Rows, from: usize) -> Value {
    let is_cut = read.rows.iter().flatten().any(|field| field.is_cut);
    let next = (read.has_more && read.can_go_on).then(|| from + read.rows.len());
    let value = |Field { text, is_cut }: &Field| match (text, is_cut) {
        (Some(text), true) => json!(format!("{text}…")),
        (text, _) => json!(text),
    };
    let rows: Vec<Vec<Value>> = read
        .rows
        .iter()
        .map(|row| row.iter().map(value).collect())
        .collect();
    let columns: Vec<_> = read.columns.iter().map(described).collect();
    let mut told = json!({
        "database": about,
        "columns": columns,
        "rows": rows,
        "hasMore": read.has_more,
    });
    if let Some(next) = next {
        told["goOnFrom"] = json!(next);
    }
    if is_cut {
        told["note"] = json!("A value that ends in … is longer than shown.");
    }
    told
}

fn said(why: &NotRead) -> String {
    match why {
        NotRead::ChatIsElsewhere => "This chat has no folder on this computer, so its databases can't be read here.",
        NotRead::NoSuchChat | NotRead::NoRight => UNAVAILABLE,
        NotRead::NotOnRecord => "Nothing was read, because it could not be written down.",
        NotRead::Busy => "Too many databases are read right now. Ask again in a moment.",
        NotRead::Late | NotRead::Broken => "The database gave no answer.",
        NotRead::Stopped => "This was stopped.",
        NotRead::Refused(why) => match why {
            Refusal::Query(message) => return format!("The database refused it: {message}"),
            Refusal::Gone => "That database is not there any more.",
            Refusal::AnotherNow => "The project names another database there now. List them again.",
            Refusal::Elsewhere => "That database is on another computer. Only one on this computer can be read.",
            Refusal::NoTable => "It has no such table. List its tables.",
            Refusal::TooSlow => "It took longer than 10 seconds, so it was ended. Ask for less.",
            Refusal::Unreachable => "Nothing answers at its address. It may not be running.",
            Refusal::Interrupted => "The file can't be opened for reading alone. A program that wrote it may have ended halfway.",
            Refusal::SignIn => "It refused the sign-in that the project's address has.",
            Refusal::NotUnderstood => UNREADABLE,
        },
    }
    .to_owned()
}

pub fn answer(result: Result<Value, String>) -> Value {
    match result {
        Ok(value) => {
            json!({"isError": false, "content": [{"type": "text", "text": value.to_string()}], "structuredContent": value})
        }
        Err(why) => json!({"isError": true, "content": [{"type": "text", "text": why}]}),
    }
}

pub fn unavailable() -> Value {
    answer(Err(UNAVAILABLE.to_owned()))
}

pub fn definitions() -> Vec<Value> {
    let reads = json!({"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false});
    let database = json!({"type": "string", "minLength": 1, "maxLength": 4400, "description": "Which one, as list_databases names it, such as .env#DATABASE_URL or prisma/dev.db. Leave it out when the project has one."});
    vec![
        json!({
            "name": LIST,
            "description": "The databases of this chat's project: the Postgres ones that its .env files name, and its SQLite files. Never their passwords. Only those on this computer can be read.",
            "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false},
            "annotations": reads,
        }),
        json!({
            "name": TABLES,
            "description": "The tables and views of a database of this chat's project.",
            "inputSchema": {"type": "object", "properties": {"database": database}, "additionalProperties": false},
            "annotations": reads,
        }),
        json!({
            "name": ROWS,
            "description": "Look into a database of this chat's project: the columns of a table with their kinds and keys, and its first rows, or the answer to one SQL query. It only reads: nothing that writes gets through. Use it to check what a command or migration did instead of a database's own command line. At most 200 rows; goOnFrom says where the next ones start. The person can look at the same tables beside the chat, under Database. SQL runs with the rights of the project's own sign-in.",
            "inputSchema": {"type": "object", "properties": {
                "database": database,
                "table": {"type": "string", "minLength": 1, "maxLength": 1024, "description": "The table to read. Either this or sql."},
                "schema": {"type": "string", "minLength": 1, "maxLength": 1024, "description": "The table's schema, when it is not the usual one."},
                "from": {"type": "integer", "minimum": 0, "description": "How many rows of the table to pass over."},
                "sql": {"type": "string", "minLength": 1, "maxLength": MOST_SQL, "description": "One query that only reads."},
            }, "additionalProperties": false},
            "annotations": reads,
        }),
    ]
}
