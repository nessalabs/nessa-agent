use std::path::PathBuf;

use nessa_databases_talk::{
    Asked, Column, Database, Engine, Field, Found, Refusal, Rows, TableName, MAX_NAME_CHARS,
    MAX_SOURCE_CHARS, MAX_SQL_BYTES, MOST_FOR_A_READ, ROWS_IN_A_PART,
};
use nessa_gateway_readers::Stop;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::reading::{About, Asking, NotRead, Reading, Until};

const LIST: &str = "list_databases";
const TABLES: &str = "list_tables";
const ROWS: &str = "read_rows";
const UNREADABLE: &str =
    "The arguments could not be read. read_rows takes either a table or sql, and not too much at once.";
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
        let about = match &self.0 {
            What::List => None,
            What::Tables(_) => Some(About::Tables),
            What::Rows(_, asked, _) => Some(About::of(asked)),
        };
        let refuse = |why: NotRead| {
            let (asking, about) = (asking.clone(), about.clone());
            async move {
                match about {
                    Some(about) => reading.refuse(asking, about, why).await,
                    None => why,
                }
            }
        };
        let found = match &folder {
            Some(folder) => reading.find(folder, stop.clone()).await,
            None => Err(NotRead::ChatIsElsewhere),
        };
        let (folder, found) = match (folder, found) {
            (Some(folder), Ok(found)) => (folder, found),
            (_, Err(why)) => return Err(said(&refuse(why).await)),
            (None, Ok(_)) => return Err(said(&refuse(NotRead::ChatIsElsewhere).await)),
        };
        let until = Until::Stopped(stop);
        match self.0 {
            What::List => {
                let databases: Vec<_> = found.databases.iter().map(told).collect();
                Ok(json!({ "databases": databases, "hasMore": found.has_more }))
            }
            What::Tables(source) => {
                let database = match the_one(found, source.as_deref()) {
                    Ok(database) => database,
                    Err(words) => return Err(none_opened(refuse(NOT_NAMED).await, words)),
                };
                let about = told(&database);
                let read = reading.tables(asking, Ok(&folder), database, until).await;
                let read = read.map_err(|why| said(&why))?;
                let tables: Vec<_> = read.tables.iter().map(named).collect();
                Ok(json!({ "database": about, "tables": tables, "hasMore": read.has_more }))
            }
            What::Rows(source, asked, from) => {
                let database = match the_one(found, source.as_deref()) {
                    Ok(database) => database,
                    Err(words) => return Err(none_opened(refuse(NOT_NAMED).await, words)),
                };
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

const NOT_NAMED: NotRead = NotRead::Refused(Refusal::Gone);

fn none_opened(kept: NotRead, words: String) -> String {
    if kept == NOT_NAMED {
        words
    } else {
        said(&kept)
    }
}

fn the_one(found: Found, source: Option<&str>) -> Result<Database, String> {
    let here: Vec<_> = found
        .databases
        .iter()
        .filter(|one| one.is_here)
        .map(|one| one.source.as_str())
        .collect();
    let more = if found.has_more {
        " There may be more, because the folder has too much to look through."
    } else {
        ""
    };
    let mut fits = found
        .databases
        .iter()
        .filter(|one| source.map_or(one.is_here, |source| one.source == source));
    match (fits.next(), fits.next()) {
        (Some(one), None) => Ok(one.clone()),
        (Some(_), Some(_)) => Err(format!("Name one of the databases: {}.{more}", here.join(", "))),
        (None, _) if source.is_some() && !here.is_empty() => Err(format!(
            "This project has no such database. It has: {}.{more}",
            here.join(", ")
        )),
        (None, _) => Err(format!(
            "This project names no database on this computer in its .env files, and has no SQLite file.{more}"
        )),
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
            Refusal::TooSlow => return format!("It took longer than {} seconds, so it was ended. Ask for less.", MOST_FOR_A_READ.as_secs()),
            Refusal::Unreachable => "Nothing answers at its address. It may not be running.",
            Refusal::InUse
            | Refusal::TooLarge
            | Refusal::NoRoom
            | Refusal::NotAllowed
            | Refusal::NoProgram => "The database can't be read now.",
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
    let database = json!({"type": "string", "minLength": 1, "maxLength": MAX_SOURCE_CHARS, "description": "Which one, as list_databases names it, such as .env#DATABASE_URL or prisma/dev.db. Leave it out when the project has one."});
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
            "description": format!("Look into a database of this chat's project: the columns of a table with their kinds and keys, and its first rows, or the answer to one SQL query. It only reads: nothing that writes gets through. Use it to check what a command or migration did instead of a database's own command line. At most {ROWS_IN_A_PART} rows; goOnFrom says where the next ones start. The person can look at the same tables beside the chat, under Database. SQL runs with the rights of the project's own sign-in."),
            "inputSchema": {"type": "object", "properties": {
                "database": database,
                "table": {"type": "string", "minLength": 1, "maxLength": MAX_NAME_CHARS, "description": "The table to read. Either this or sql."},
                "schema": {"type": "string", "minLength": 1, "maxLength": MAX_NAME_CHARS, "description": "The table's schema, when it is not the usual one."},
                "from": {"type": "integer", "minimum": 0, "description": "How many rows of the table to pass over."},
                "sql": {"type": "string", "minLength": 1, "maxLength": MAX_SQL_BYTES, "description": format!("One query that only reads, of at most {} KiB.", MAX_SQL_BYTES / 1024)},
            }, "additionalProperties": false},
            "annotations": reads,
        }),
    ]
}
